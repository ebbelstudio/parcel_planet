//! Track G: lines and the firm networks, through commands and queries.
//! Line runs with sites follow once track B gives its sites.

use content::ContentSet;
use protocol::chain::{Departure, TransportMode};
use protocol::*;
use serde_json::json;
use sim::Game;
use std::sync::{Arc, OnceLock};

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| Arc::new(ContentSet::load_repo_default().expect("valid content").content))
        .clone()
}

fn new_game() -> Game {
    let mut s = GameSettings::new(11, SetupId::new("small_test").unwrap());
    s.firms = 2;
    Game::new(s, content()).expect("game starts").0
}

fn apply(g: &mut Game, firm: u32, command: Command) -> CommandOutcome {
    let env = CommandEnvelope { version: COMMAND_VERSION, tick: g.tick(), firm: FirmId(firm), seq: 0, command };
    g.apply(&env)
}

fn rejected(outcome: CommandOutcome) -> RejectCode {
    match outcome {
        CommandOutcome::Rejected { reject } => reject.code,
        CommandOutcome::Accepted { events } => panic!("accepted: {events:?}"),
    }
}

#[test]
fn line_commands_refuse_unknown_lines_and_sites_and_change_nothing() {
    let mut g = new_game();
    let before = g.checksum();
    let set = Command::LineSet {
        line: None,
        from: SiteId(1),
        to: SiteId(2),
        mode: TransportMode::Road,
        departures: vec![Departure { minute: 22 * 60, weekdays: 0, cutoff_minutes: None }],
        cutoff_minutes: 30,
        vehicle: None,
        driver: None,
    };
    assert_eq!(rejected(apply(&mut g, 0, set)), RejectCode::LineSetUnknownSite);
    assert_eq!(rejected(apply(&mut g, 0, Command::LineRemove { line: LineId(7) })), RejectCode::UnknownLine);
    assert_eq!(g.checksum(), before);
}

#[test]
fn line_and_network_queries_answer() {
    let g = new_game();
    let info = g.query("line.info", &json!({"line": 7})).expect("line.info");
    assert_eq!(info["implemented"], true);
    assert_eq!(info["line"], json!(null));
    let net = g.query("firm.network", &json!({"firm": 0})).expect("firm.network");
    assert_eq!(net["implemented"], true);
    assert_eq!(net["lines"], json!([]));
    let table = g.query("route.table", &json!({"site": 1})).expect("route.table");
    assert_eq!(table["implemented"], true);
    assert_eq!(table["rows"], json!([]));
}
