//! Authoritative game session.
//!
//! The session owns the simulation, puts incoming commands into the fixed
//! order (tick, firm, arrival number), runs them only at the start of a tick,
//! records the replay with state checksums and runs the self-checks. The
//! local single-player game, the headless program and later the network
//! server all use this type.

use content::ContentSet;
use protocol::{
    COMMAND_VERSION, Command, CommandEnvelope, CommandOutcome, EventEnvelope, FirmId, GameSettings,
    Replay, ReplayCheckpoint, Tick,
};
use serde::{Deserialize, Serialize};
use sim::{Game, GameError, InvariantViolation};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::Instant;

pub use sim::QueryError;

/// Session options.
#[derive(Clone, Debug)]
pub struct SessionConfig {
    /// Record a state checksum every this many ticks (0 = only on export).
    pub checkpoint_every: u64,
    /// Run the self-checks every this many ticks (developer mode: 1).
    /// 0 = once per game hour.
    pub invariants_every: u64,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            // Every 6 game hours. A checksum over the full state costs about
            // 2.6 ms at 100,000 citizens (docs/berichte/lasttest-100k.md), so
            // hourly checkpoints made fast-forward 6x slower than the simulation.
            checkpoint_every: 2160,
            invariants_every: 0,
        }
    }
}

impl SessionConfig {
    /// Developer mode: self-checks after every tick, dense checkpoints.
    pub fn developer() -> Self {
        Self {
            checkpoint_every: 60,
            invariants_every: 1,
        }
    }
}

/// Result of advancing time.
#[derive(Debug, Default, Serialize)]
pub struct Advance {
    pub from: Tick,
    pub to: Tick,
    /// Outcomes of queued commands that ran during the advance, by `seq`.
    pub outcomes: Vec<(u64, CommandOutcome)>,
    pub events: Vec<EventEnvelope>,
    pub violations: Vec<InvariantViolation>,
}

/// Wall-clock timing of recent ticks.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PerfStats {
    pub tick: Tick,
    pub ticks_measured: usize,
    pub last_tick_ms: f64,
    pub mean_tick_ms: f64,
    pub max_tick_ms: f64,
    pub sim_memory_bytes: u64,
    pub citizens: u64,
    pub queued_citizen_events: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Game(#[from] GameError),
    #[error("cannot decode save game: {0}")]
    Decode(String),
}

#[derive(Serialize, Deserialize)]
struct SaveGame {
    format_version: u16,
    /// State snapshot (`sim::Game::save`).
    game: Vec<u8>,
    /// Full command history since game start, for crash reports and replays.
    replay: Replay,
    next_seq: u64,
}

const SESSION_SAVE_VERSION: u16 = 1;
const TIMING_WINDOW: usize = 1000;

pub struct Session {
    game: Game,
    config: SessionConfig,
    replay: Replay,
    pending: BTreeMap<(Tick, FirmId, u64), CommandEnvelope>,
    next_seq: u64,
    timings_ns: VecDeque<u64>,
    violations: Vec<InvariantViolation>,
}

impl Session {
    /// Start a new game. Returns the session and the world generation events.
    pub fn new(
        settings: GameSettings,
        content: Arc<ContentSet>,
        config: SessionConfig,
    ) -> Result<(Session, Vec<EventEnvelope>), SessionError> {
        let checksum = content.checksum();
        let (game, events) = Game::new(settings.clone(), content)?;
        let replay = Replay::new(settings, checksum);
        Ok((Session::from_parts(game, config, replay, 0), events))
    }

    fn from_parts(game: Game, config: SessionConfig, replay: Replay, next_seq: u64) -> Session {
        Session {
            game,
            config,
            replay,
            pending: BTreeMap::new(),
            next_seq,
            timings_ns: VecDeque::with_capacity(TIMING_WINDOW),
            violations: Vec::new(),
        }
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    /// Mutable access for runtime options that are not game state
    /// (`watch_citizens`). Never use it to change the state.
    pub fn game_options(&mut self) -> &mut Game {
        &mut self.game
    }

    pub fn tick(&self) -> Tick {
        self.game.tick()
    }

    fn envelope(&mut self, firm: FirmId, tick: Tick, command: Command) -> CommandEnvelope {
        let seq = self.next_seq;
        self.next_seq += 1;
        CommandEnvelope {
            version: COMMAND_VERSION,
            tick,
            firm,
            seq,
            command,
        }
    }

    /// Run a command right away, i.e. at the start of the next tick, and
    /// return its outcome. This is what the test interface uses.
    pub fn send(&mut self, firm: FirmId, command: Command) -> CommandOutcome {
        let env = self.envelope(firm, self.game.tick(), command);
        self.execute(env)
    }

    /// Queue a command for a later tick (network clients). Returns its `seq`.
    pub fn submit(&mut self, firm: FirmId, at: Tick, command: Command) -> u64 {
        let at = at.max(self.game.tick());
        let env = self.envelope(firm, at, command);
        let seq = env.seq;
        self.pending.insert(env.order_key(), env);
        seq
    }

    fn execute(&mut self, env: CommandEnvelope) -> CommandOutcome {
        let outcome = self.game.apply(&env);
        // Rejected commands are recorded too: they must reject again on replay.
        self.replay.commands.push(env);
        outcome
    }

    /// Advance by `ticks` ticks.
    pub fn advance(&mut self, ticks: u64) -> Advance {
        let mut result = Advance {
            from: self.game.tick(),
            ..Default::default()
        };
        for _ in 0..ticks {
            self.run_pending(&mut result);
            let start = Instant::now();
            let mut events = self.game.step();
            self.record_timing(start.elapsed().as_nanos() as u64);
            result.events.append(&mut events);
            self.after_tick(&mut result);
        }
        result.to = self.game.tick();
        result
    }

    /// Advance until `stop` returns true for an event, at most `max_ticks`.
    pub fn advance_until(
        &mut self,
        max_ticks: u64,
        mut stop: impl FnMut(&EventEnvelope) -> bool,
    ) -> Advance {
        let mut result = Advance {
            from: self.game.tick(),
            ..Default::default()
        };
        for _ in 0..max_ticks {
            self.run_pending(&mut result);
            let start = Instant::now();
            let mut events = self.game.step();
            self.record_timing(start.elapsed().as_nanos() as u64);
            let hit = events.iter().any(&mut stop);
            result.events.append(&mut events);
            self.after_tick(&mut result);
            if hit {
                break;
            }
        }
        result.to = self.game.tick();
        result
    }

    fn run_pending(&mut self, result: &mut Advance) {
        let now = self.game.tick();
        while let Some(entry) = self.pending.first_entry() {
            if entry.key().0 > now {
                break;
            }
            let mut env = entry.remove();
            env.tick = now;
            let seq = env.seq;
            let outcome = self.execute(env);
            if let CommandOutcome::Accepted { events } = &outcome {
                result.events.extend(events.iter().cloned());
            }
            result.outcomes.push((seq, outcome));
        }
    }

    fn after_tick(&mut self, result: &mut Advance) {
        let tick = self.game.tick();
        let every = match self.config.invariants_every {
            0 => 3600 / self.game.clock().seconds_per_tick,
            n => n,
        };
        if tick.0.is_multiple_of(every) {
            let found = self.game.check_invariants();
            result.violations.extend(found.iter().cloned());
            self.violations.extend(found);
        }
        if self.config.checkpoint_every > 0 && tick.0.is_multiple_of(self.config.checkpoint_every) {
            self.replay.checkpoints.push(ReplayCheckpoint {
                tick,
                checksum: self.game.checksum(),
            });
        }
        self.replay.end_tick = tick;
    }

    fn record_timing(&mut self, ns: u64) {
        if self.timings_ns.len() == TIMING_WINDOW {
            self.timings_ns.pop_front();
        }
        self.timings_ns.push_back(ns);
    }

    /// Run the self-checks now.
    pub fn check_invariants(&mut self) -> Vec<InvariantViolation> {
        let found = self.game.check_invariants();
        self.violations.extend(found.iter().cloned());
        found
    }

    /// All rule violations since the session started.
    pub fn violations(&self) -> &[InvariantViolation] {
        &self.violations
    }

    pub fn query(
        &self,
        name: &str,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, QueryError> {
        self.game.query(name, args)
    }

    pub fn checksum(&self) -> u64 {
        self.game.checksum()
    }

    /// The replay up to now, with a checksum for the current tick.
    pub fn replay(&self) -> Replay {
        let mut replay = self.replay.clone();
        let tick = self.game.tick();
        if replay.checkpoints.last().is_none_or(|c| c.tick != tick) {
            replay.checkpoints.push(ReplayCheckpoint {
                tick,
                checksum: self.game.checksum(),
            });
        }
        replay.end_tick = tick;
        replay
    }

    pub fn perf_stats(&self) -> PerfStats {
        let n = self.timings_ns.len();
        let to_ms = |ns: u64| ns as f64 / 1e6;
        PerfStats {
            tick: self.game.tick(),
            ticks_measured: n,
            last_tick_ms: self.timings_ns.back().copied().map(to_ms).unwrap_or(0.0),
            mean_tick_ms: if n == 0 {
                0.0
            } else {
                to_ms(self.timings_ns.iter().sum::<u64>()) / n as f64
            },
            max_tick_ms: self
                .timings_ns
                .iter()
                .copied()
                .max()
                .map(to_ms)
                .unwrap_or(0.0),
            sim_memory_bytes: self.game.memory_estimate() as u64,
            citizens: self.game.state().citizens.len() as u64,
            queued_citizen_events: self.game.queued_events() as u64,
        }
    }

    /// Save game: state snapshot plus the command history.
    pub fn save(&self) -> Vec<u8> {
        let save = SaveGame {
            format_version: SESSION_SAVE_VERSION,
            game: self.game.save(),
            replay: self.replay(),
            next_seq: self.next_seq,
        };
        postcard::to_stdvec(&save).expect("save game serializes")
    }

    pub fn load(
        bytes: &[u8],
        content: Arc<ContentSet>,
        config: SessionConfig,
    ) -> Result<Session, SessionError> {
        let save: SaveGame =
            postcard::from_bytes(bytes).map_err(|e| SessionError::Decode(e.to_string()))?;
        if save.format_version != SESSION_SAVE_VERSION {
            return Err(SessionError::Decode(format!(
                "unsupported session save version {}",
                save.format_version
            )));
        }
        let game = Game::load(&save.game, content)?;
        Ok(Session::from_parts(
            game,
            config,
            save.replay,
            save.next_seq,
        ))
    }
}

/// Result of playing back a replay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReplayReport {
    pub ok: bool,
    pub ticks: u64,
    pub checkpoints_checked: usize,
    pub content_checksum_matches: bool,
    /// First checkpoint whose checksum differs.
    pub first_divergence: Option<Divergence>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Divergence {
    pub tick: Tick,
    pub expected: String,
    pub found: String,
}

/// Play back a replay from the start and compare every checkpoint.
pub fn replay_run(replay: &Replay, content: Arc<ContentSet>) -> ReplayReport {
    let content_checksum_matches = content.checksum() == replay.content_checksum;
    let mut report = ReplayReport {
        ok: false,
        ticks: 0,
        checkpoints_checked: 0,
        content_checksum_matches,
        first_divergence: None,
        error: None,
    };
    let (mut game, _) = match Game::new(replay.settings.clone(), content) {
        Ok(g) => g,
        Err(e) => {
            report.error = Some(e.to_string());
            return report;
        }
    };
    let mut commands = replay.commands.iter().peekable();
    let mut checkpoints = replay.checkpoints.iter().peekable();
    // Checkpoints at tick 0 (before any step).
    loop {
        let now = game.tick();
        while let Some(cp) = checkpoints.peek() {
            if cp.tick > now {
                break;
            }
            if cp.tick == now {
                report.checkpoints_checked += 1;
                let found = game.checksum();
                if found != cp.checksum {
                    report.first_divergence = Some(Divergence {
                        tick: now,
                        expected: format!("{:016x}", cp.checksum),
                        found: format!("{found:016x}"),
                    });
                    report.ticks = now.0;
                    return report;
                }
            }
            checkpoints.next();
        }
        if now >= replay.end_tick {
            break;
        }
        while let Some(env) = commands.peek() {
            if env.tick > now {
                break;
            }
            game.apply(env);
            commands.next();
        }
        game.step();
    }
    report.ticks = game.tick().0;
    report.ok = content_checksum_matches;
    if !content_checksum_matches {
        report.error = Some("replay was recorded with different content data".into());
    }
    report
}
