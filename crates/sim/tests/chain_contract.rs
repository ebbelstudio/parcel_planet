//! The contract of the shipment chain has no effect yet
//! (`docs/specs/sendungskette-abnahme/spur-0.md` 0-21, 0-74): every chain
//! command is turned down with one fixed code and changes nothing, every
//! chain query answers with an empty view, and no chain event happens.

use content::ContentSet;
use protocol::catalog::{QUERIES, command_examples};
use protocol::chain::{is_chain_query, owner};
use protocol::*;
use serde_json::Value;
use sim::{Game, QueryError};
use std::sync::{Arc, OnceLock};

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

fn new_game() -> Game {
    let mut s = GameSettings::new(11, SetupId::new("small_test").unwrap());
    s.firms = 2;
    Game::new(s, content()).expect("game starts").0
}

/// Tracks that filled their bodies; they answer for real (their own tests).
const FILLED: [char; 3] = ['A', 'B', 'C'];

#[test]
fn every_chain_command_is_turned_down_and_changes_nothing() {
    let mut g = new_game();
    let before = g.checksum();
    let mut seen = 0;
    for (seq, (command, _)) in command_examples().into_iter().enumerate() {
        // tracks that filled their bodies answer for real (their own tests)
        if !command.is_chain() || FILLED.contains(&owner(command.name()).expect("owner").track) {
            continue;
        }
        seen += 1;
        let name = command.name();
        let env = CommandEnvelope {
            version: COMMAND_VERSION,
            tick: g.tick(),
            firm: FirmId(0),
            seq: seq as u64,
            command,
        };
        match g.apply(&env) {
            CommandOutcome::Rejected { reject } => {
                assert_eq!(reject.code, RejectCode::NotImplemented, "{name}");
            }
            CommandOutcome::Accepted { events } => panic!("{name} was accepted: {events:?}"),
        }
        assert_eq!(g.checksum(), before, "{name} changed the state");
    }
    assert!(seen >= 20, "{seen} chain commands");
    assert!(g.check_invariants().is_empty());
}

fn args(example: &str) -> Value {
    serde_json::from_str(example).expect("example args are JSON")
}

#[test]
fn every_unfilled_chain_query_answers_empty() {
    let g = new_game();
    let chain: Vec<_> = QUERIES.iter().filter(|q| is_chain_query(q.name)).collect();
    assert!(chain.len() >= 15);
    for q in chain {
        if FILLED.contains(&owner(q.name).expect("owner").track) {
            continue;
        }
        let answer = g
            .query(q.name, &args(q.example_args))
            .unwrap_or_else(|e| panic!("{}: {e:?}", q.name));
        assert_eq!(answer["implemented"], false, "{}: {answer}", q.name);
        // A private answer about one firm is closed to the others.
        let mut a = args(q.example_args);
        if let Some(firm) = a.get("firm").and_then(Value::as_u64)
            && !owner(q.name).expect("owner").public
        {
            a["viewer"] = (firm + 1).into();
            assert!(
                matches!(g.query(q.name, &a), Err(QueryError::NotVisible(_))),
                "{} is visible to another firm",
                q.name
            );
        }
    }
}

/// No chain event of an unfilled track in three days of the reference world (0-74).
#[test]
fn no_chain_event_happens() {
    let mut g = new_game();
    let days = 3 * g.clock().ticks_per_day;
    let prefixes = [
        "parcel.", "unit.", "tour.", "line.", "voyage.", "handover.", "loyalty.", "build.",
        "customs.", "contract.", "site.", "grid.", "staff.", "slot.", "sortplan.",
    ];
    for _ in 0..days {
        for e in g.step() {
            let name = e.event.name();
            // track A creates shipments from occasions (parcel.created)
            if owner(name).is_some_and(|o| o.track == 'A') {
                continue;
            }
            assert!(
                !prefixes.iter().any(|p| name.starts_with(p)),
                "chain event {name} at tick {}",
                e.tick.0
            );
        }
    }
    assert!(g.check_invariants().is_empty());
}
