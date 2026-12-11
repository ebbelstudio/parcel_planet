//! Verification of the shipment chain (track S,
//! `docs/specs/sendungskette-abnahme/spur-s.md`): the scenario list
//! `scripts/chain/scenarios.ron`, its rules and one test per scenario.
//!
//! A scenario is `pending` while a command, query or test world it needs is
//! still the empty body of track 0 (`command.not_implemented`, a query
//! answer with `implemented: false`, a setup that does not exist). Its test
//! then only checks that the prerequisite really is still missing and prints
//! `PENDING <name> waits for <track>: <name>` (S-06). Once every
//! prerequisite is delivered it prints `UNLOCK <name>` (S-07); the track S
//! thread then writes the scenario and sets it `active`.

use content::ContentSet;
use protocol::catalog::{QUERIES, command_examples};
use protocol::chain::{NameKind, owner};
use protocol::*;
use serde::Deserialize;
use serde_json::Value;
use sim::Game;
use sim::chain::testkit::World;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Number of scenarios still `pending`. Only ever lowered: each unlock
/// lowers it by one; raising it is a visible test change (S-08).
const MAX_PENDING: usize = 31;
/// Rows of `scripts/chain/known-failures.md`. Only ever lowered (S-08).
const MAX_KNOWN_FAILURES: usize = 0;

/// Files under `crates/sim/tests/` named `chain_*.rs` that belong to track 0,
/// not to track S; the guards of track S leave them alone.
const FOREIGN_FILES: &[&str] = &["chain_contract.rs", "chain_worlds.rs"];

// ----- the scenario list -----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Stage {
    Fast,
    Integration,
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum State {
    Active,
    Pending,
}

#[derive(Clone, Debug, Deserialize)]
struct Gate {
    track: char,
    /// A chain command or query name, or `setup:<id>`.
    name: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Scenario {
    name: String,
    world: String,
    seed: u64,
    start: String,
    tracks: String,
    stage: Stage,
    limit_s: u32,
    days: u32,
    state: State,
    criteria: Vec<String>,
    waits_for: Vec<Gate>,
}

fn root() -> PathBuf {
    content::repo_root()
}

fn chain_dir() -> PathBuf {
    root().join("scripts/chain")
}

fn scenarios() -> &'static [Scenario] {
    static LIST: OnceLock<Vec<Scenario>> = OnceLock::new();
    LIST.get_or_init(|| {
        let path = chain_dir().join("scenarios.ron");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        ron::from_str(&text).unwrap_or_else(|e| panic!("{path:?}: {e}"))
    })
}

fn scenario(name: &str) -> &'static Scenario {
    scenarios()
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("{name} is not in scripts/chain/scenarios.ron"))
}

/// The 31 names the list must hold (S-01).
fn required_names() -> Vec<String> {
    let mut out = Vec::new();
    out.extend((0..=11).map(|i| format!("station_{i:02}")));
    out.extend((1..=10).map(|i| format!("variant_{i:02}")));
    out.extend((1..=8).map(|i| format!("incident_{i:02}")));
    out.push("door_to_door".into());
    out
}

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| {
            Arc::new(
                ContentSet::load_repo_default()
                    .expect("valid content")
                    .content,
            )
        })
        .clone()
}

/// The fixed seed of a test world from `chain::testkit` (None: the world is
/// not there yet).
fn world_seed(world: &str) -> Option<u64> {
    World::ALL
        .into_iter()
        .find(|w| w.setup() == world)
        .map(World::seed)
}

// ----- probing what the tracks have delivered -----

/// True once the track has filled `gate`: the command no longer answers
/// `command.not_implemented`, the query no longer `implemented: false`, the
/// setup exists.
fn delivered(gate: &str) -> bool {
    static CACHE: OnceLock<BTreeMap<String, bool>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let names: BTreeSet<&str> = scenarios()
            .iter()
            .flat_map(|s| s.waits_for.iter().map(|g| g.name.as_str()))
            .collect();
        let mut game = probe_game();
        names
            .into_iter()
            .map(|n| (n.to_string(), probe(&mut game, n)))
            .collect()
    });
    cache[gate]
}

fn probe_game() -> Game {
    let mut s = GameSettings::new(11, SetupId::new("small_test").expect("setup id"));
    s.firms = 2;
    Game::new(s, content()).expect("game starts").0
}

fn probe(game: &mut Game, gate: &str) -> bool {
    if let Some(setup) = gate.strip_prefix("setup:") {
        return SetupId::new(setup)
            .map(|id| content().setups.contains_key(&id))
            .unwrap_or(false);
    }
    let owner = owner(gate).unwrap_or_else(|| panic!("{gate} is no name of the chain"));
    match owner.kind {
        NameKind::Command => {
            let (command, _) = command_examples()
                .into_iter()
                .find(|(c, _)| c.name() == gate)
                .unwrap_or_else(|| panic!("no catalog example for {gate}"));
            let env = CommandEnvelope {
                version: COMMAND_VERSION,
                tick: game.tick(),
                firm: FirmId(0),
                seq: 0,
                command,
            };
            !matches!(
                game.apply(&env),
                CommandOutcome::Rejected { reject } if reject.code == RejectCode::NotImplemented
            )
        }
        NameKind::Query => {
            let info = QUERIES
                .iter()
                .find(|q| q.name == gate)
                .unwrap_or_else(|| panic!("no catalog entry for {gate}"));
            let args: Value = serde_json::from_str(info.example_args).expect("example args");
            match game.query(gate, &args) {
                Ok(answer) => answer["implemented"] != Value::Bool(false),
                // The stub always answers; an error comes from a real body.
                Err(_) => true,
            }
        }
        NameKind::Event => panic!("{gate}: an event cannot be probed, name its command or query"),
    }
}

// ----- one test per scenario -----

/// Runs scenario `name` according to its state in the list.
fn run(name: &str) {
    let s = scenario(name);
    match s.state {
        State::Pending => {
            let missing: Vec<&Gate> = s.waits_for.iter().filter(|g| !delivered(&g.name)).collect();
            for g in s.waits_for.iter().filter(|g| delivered(&g.name)) {
                println!("DELIVERED {name}: {} by track {}", g.name, g.track);
            }
            if missing.is_empty() {
                println!("UNLOCK {name}: every prerequisite is delivered, write the scenario and set it active");
            }
            for g in missing {
                println!("PENDING {name} waits for {}: {}", g.track, g.name);
            }
        }
        State::Active => panic!("{name} is active but has no scenario body yet"),
    }
}

macro_rules! scenarios {
    ($($name:ident),* $(,)?) => {
        $( #[test] fn $name() { run(stringify!($name)); } )*
        /// Names of the scenario tests in this file (S-02).
        const SCENARIO_TESTS: &[&str] = &[$(stringify!($name)),*];
    };
}

scenarios!(
    station_00, station_01, station_02, station_03, station_04, station_05, station_06,
    station_07, station_08, station_09, station_10, station_11,
    variant_01, variant_02, variant_03, variant_04, variant_05, variant_06, variant_07,
    variant_08, variant_09, variant_10,
    incident_01, incident_02, incident_03, incident_04, incident_05, incident_06,
    incident_07, incident_08,
    door_to_door,
);

// ----- rules of the list -----

/// S-01, S-10: the list holds exactly the 31 scenarios, every field is
/// filled and fits the stage rules.
#[test]
fn chain_scenario_list_is_complete() {
    let list = scenarios();
    let names: Vec<String> = list.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, required_names(), "scenario names and order");

    let spec = std::fs::read_to_string(root().join("docs/specs/sendungskette-abnahme/spur-s.md"))
        .expect("spur-s.md");
    let content = content();
    for s in list {
        let n = &s.name;
        assert!(!s.criteria.is_empty(), "{n}: no criteria");
        for c in &s.criteria {
            assert!(spec.contains(&format!("| {c} |")), "{n}: criterion {c} not in spur-s.md");
        }
        assert!(!s.tracks.is_empty(), "{n}: no tracks");
        assert!(s.limit_s > 0 && s.days > 0, "{n}: limit and days");
        // The world: an existing chain world with its fixed seed, or one
        // that is still missing and named as a gate.
        match world_seed(&s.world) {
            Some(seed) => assert_eq!(s.seed, seed, "{n}: seed of {}", s.world),
            None => assert!(
                s.state == State::Pending
                    && s.waits_for.iter().any(|g| g.name == format!("setup:{}", s.world)),
                "{n}: world {} is no test world and not awaited",
                s.world
            ),
        }
        for g in &s.waits_for {
            assert!(s.tracks.contains(g.track), "{n}: gate track {} not in tracks", g.track);
            if !g.name.starts_with("setup:") {
                let o = owner(&g.name).unwrap_or_else(|| panic!("{n}: {} unknown", g.name));
                assert_eq!(o.track, g.track, "{n}: {} belongs to track {}", g.name, o.track);
            }
        }
        if s.state == State::Pending {
            assert!(!s.waits_for.is_empty(), "{n}: pending without a gate");
        }
        // Stages (S-10) and time limits (S-11).
        let citizens = SetupId::new(&s.world)
            .ok()
            .and_then(|id| content.setups.get(&id))
            .map(|setup| setup.citizens);
        match s.stage {
            Stage::Fast => {
                assert!(s.days <= 1 && citizens.is_some_and(|c| c <= 300), "{n}: too big for fast");
                assert!(s.limit_s <= 3, "{n}: fast limit");
            }
            Stage::Integration => assert!(s.limit_s <= 15, "{n}: integration limit"),
            Stage::Long => {}
        }
        assert_eq!(s.stage == Stage::Long, n == "door_to_door", "{n}: only door_to_door is long");
    }
}

/// S-02: each active scenario has its test and its script, and there is no
/// test or script without an entry.
#[test]
fn chain_scenarios_have_test_and_script() {
    let names: BTreeSet<&str> = scenarios().iter().map(|s| s.name.as_str()).collect();
    for t in SCENARIO_TESTS {
        assert!(names.contains(t), "test {t} has no entry");
    }
    for s in scenarios() {
        assert!(SCENARIO_TESTS.contains(&s.name.as_str()), "{} has no test", s.name);
        if s.state == State::Active {
            let script = chain_dir().join(format!("{}.txt", s.name));
            assert!(script.is_file(), "{}: script {script:?} missing", s.name);
        }
    }
    for entry in std::fs::read_dir(chain_dir()).expect("scripts/chain") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "txt") {
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            let s = scenarios().iter().find(|s| s.name == stem);
            assert!(
                s.is_some_and(|s| s.state == State::Active),
                "script {path:?} has no active entry"
            );
        }
    }
}

/// S-08: the pending list and the list of known failures only shrink.
#[test]
fn chain_pending_list_only_shrinks() {
    let pending: Vec<&str> = scenarios()
        .iter()
        .filter(|s| s.state == State::Pending)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(pending.len(), MAX_PENDING, "pending: {pending:?}");
    assert_eq!(known_failures().len(), MAX_KNOWN_FAILURES, "known failures");
    // Sammelausgabe (S-06): what waits and what can be unlocked.
    for s in scenarios().iter().filter(|s| s.state == State::Pending) {
        let missing: Vec<String> = s
            .waits_for
            .iter()
            .filter(|g| !delivered(&g.name))
            .map(|g| format!("{}: {}", g.track, g.name))
            .collect();
        if missing.is_empty() {
            println!("UNLOCK {}", s.name);
        } else {
            println!("PENDING {} waits for {}", s.name, missing.join(", "));
        }
    }
}

/// Rows of the table in `scripts/chain/known-failures.md`.
fn known_failures() -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(chain_dir().join("known-failures.md")).expect("known-failures.md");
    text.lines()
        .filter(|l| l.starts_with('|'))
        .skip(2) // header and separator
        .map(|l| {
            l.trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect()
        })
        .collect()
}

/// S-09: each known failure names an active scenario, a track, a criterion
/// and a replay that exists.
#[test]
fn chain_known_failures_are_valid() {
    for row in known_failures() {
        assert_eq!(row.len(), 7, "row {row:?}: scenario, track, criterion, expected, measured, replay, date");
        let s = scenario(&row[0]);
        assert_eq!(s.state, State::Active, "{}: a known failure must be active", row[0]);
        assert!(row[1].len() == 1, "{}: track {}", row[0], row[1]);
        assert!(!row[2].is_empty() && !row[3].is_empty() && !row[4].is_empty(), "{row:?}");
        let replay = chain_dir().join(row[5].trim_matches('`'));
        assert!(
            replay.starts_with(chain_dir().join("replays")) && replay.is_file(),
            "{}: replay {replay:?}",
            row[0]
        );
    }
}

/// S-12: from station 4 on, every variant and every incident starts from a
/// saved state under `scripts/chain/saves/` and computes at most 3 days.
#[test]
fn chain_scenarios_start_from_saves() {
    for s in scenarios() {
        let n = &s.name;
        let from_save = n.starts_with("variant_")
            || n.starts_with("incident_")
            || n.strip_prefix("station_").and_then(|i| i.parse::<u32>().ok()).is_some_and(|i| i >= 4);
        if from_save {
            assert!(s.start.starts_with("saves/"), "{n}: must start from a save");
        }
        if n != "door_to_door" {
            assert!(s.days <= 3, "{n}: at most 3 days");
        } else {
            assert_eq!(s.start, "new", "door_to_door runs without a save");
        }
        if s.start != "new" && s.state == State::Active {
            assert!(chain_dir().join(&s.start).is_file(), "{n}: {} missing", s.start);
        }
    }
}

// ----- guards on the test sources -----

/// The `chain_*.rs` files of track S.
fn own_sources() -> Vec<(PathBuf, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("tests") {
        let path = entry.expect("entry").path();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        if file.starts_with("chain_") && file.ends_with(".rs") && !FOREIGN_FILES.contains(&file.as_str()) {
            let text = std::fs::read_to_string(&path).expect("source");
            out.push((path, text));
        }
    }
    assert!(!out.is_empty());
    out
}

/// S-03, S-75: scenarios change the game only through commands and
/// `time.advance`, never by writing into its state, and use no clock, no
/// outside randomness and no floating point numbers. The patterns are built
/// at run time so this guard does not find itself.
#[test]
fn chain_scenarios_only_use_commands() {
    let forbidden = [
        ["_m", "ut("].concat(),
        ["testkit::", "with_"].concat(),
        ["uns", "afe"].concat(),
        ["System", "Time"].concat(),
        ["Instant", "::now"].concat(),
        ["ra", "nd::"].concat(),
        [": f", "64"].concat(),
        [": f", "32"].concat(),
        [" as f", "64"].concat(),
    ];
    // Setting up a lot goes through `lot.preview` and `lot.buy`.
    let allowed = ["testkit::", "with_lot"].concat();
    for (path, text) in own_sources() {
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for f in &forbidden {
                if code.contains(f.as_str()) && !code.contains(allowed.as_str()) {
                    panic!("{}:{}: `{f}` in a chain scenario: {line}", path.display(), i + 1);
                }
            }
        }
    }
}
