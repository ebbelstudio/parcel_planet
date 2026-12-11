//! The contract of the shipment chain has no effect yet
//! (`docs/specs/sendungskette-abnahme/spur-0.md` 0-21, 0-74): every chain
//! command is turned down with one fixed code and changes nothing, every
//! chain query answers with an empty view, and no chain event happens.
//! A track that fills a body adds its names to `IMPLEMENTED` and tests them
//! in its own file.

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

/// Commands and queries whose bodies are filled; their tracks test them.
const IMPLEMENTED: &[&str] = &[
    // track O
    "firm.profile",
    // track B
    "site.rent",
    "site.close",
    "site.set_hours",
    "staff.hire",
    "firm.set_brand",
    "site.info",
    // track K
    "build.wall",
    "build.remove_wall",
    "build.room_kind",
    "build.opening",
    "build.floor",
    "build.yard",
    "build.floor_height",
    "site.auto_fit",
    "grid.place",
    "grid.remove",
    "grid.rotate",
    "grid.move",
    "grid.draw_line",
    "grid.apply_blueprint",
    "site.save_template",
    "build.confirm",
    "build.cancel",
    "build.remove_opening",
    "build.remove_yard",
    "build.remove_floor",
    "template.delete",
    "template.apply",
    "site.check",
    "build.preview",
    "build.plan",
    "template.list",
    "blueprint.site",
    // track C
    "route.set",
    "tour.info",
    // track E
    "sortplan.set",
    "site.sortplan",
    "unit.info",
    // track G
    "line.set",
    "line.remove",
    "line.info",
    "firm.network",
    "route.table",
    // track H
    "slot.book",
    "voyage.list",
];

fn new_game() -> Game {
    let mut s = GameSettings::new(11, SetupId::new("small_test").unwrap());
    s.firms = 2;
    Game::new(s, content()).expect("game starts").0
}

#[test]
fn every_chain_command_is_turned_down_and_changes_nothing() {
    let mut g = new_game();
    let before = g.checksum();
    let mut seen = 0;
    for (seq, (command, _)) in command_examples().into_iter().enumerate() {
        if !command.is_chain() {
            continue;
        }
        seen += 1;
        if IMPLEMENTED.contains(&command.name()) {
            continue;
        }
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
    assert!(seen >= 27, "{seen} chain commands");
    assert!(g.check_invariants().is_empty());
}

fn args(example: &str) -> Value {
    serde_json::from_str(example).expect("example args are JSON")
}

#[test]
fn every_unfilled_chain_query_answers_empty() {
    let g = new_game();
    // the count covers all chain queries: it must not fall as tracks fill theirs
    assert!(QUERIES.iter().filter(|q| is_chain_query(q.name)).count() >= 15);
    let chain: Vec<_> = QUERIES
        .iter()
        .filter(|q| is_chain_query(q.name) && !IMPLEMENTED.contains(&q.name))
        .collect();
    // tracks that filled their bodies answer for real (their own tests)
    let filled = ['A', 'B'];
    for q in chain {
        if filled.contains(&owner(q.name).expect("owner").track) {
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
        "parcel.",
        "unit.",
        "tour.",
        "line.",
        "voyage.",
        "handover.",
        "loyalty.",
        "build.",
        "customs.",
        "contract.",
        "site.",
        "grid.",
        "staff.",
        "slot.",
        "sortplan.",
        "counter.",
        "trust.",
        "debt.",
        "template.",
        "terminal.",
        "route.",
        "state_aid.",
        "market.",
        "auction.",
        "firm.liquidated",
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

fn money_supply(g: &Game) -> Value {
    g.query("money.supply", &Value::Null).expect("money.supply")
}

/// `Game::book` moves money between the ledger and a citizen's pocket and
/// creates none; landlords and businesses count in `money.supply`.
#[test]
fn book_moves_money_and_creates_none() {
    let mut g = new_game();
    let firm = Account::Firm(FirmId(0));
    let shop = Account::Business(BuildingId(0));
    let city = Account::Landlord(CityId(0));
    let citizen = Account::Citizen(CitizenId(0));
    let ev = sim::chain::testkit::book(
        &mut g,
        firm.clone(),
        city.clone(),
        Cents(500),
        MoneyReason::Rent,
    );
    assert!(matches!(
        &ev[..],
        [Event::MoneyTransferred {
            amount: Cents(500),
            ..
        }]
    ));
    sim::chain::testkit::book(
        &mut g,
        firm,
        citizen.clone(),
        Cents(300),
        MoneyReason::Refund,
    );
    sim::chain::testkit::book(&mut g, citizen, shop, Cents(800), MoneyReason::Rent);
    let m = money_supply(&g);
    assert_eq!(m["landlords_cents"], 500);
    assert_eq!(m["businesses_cents"], 800);
    assert_eq!(m["balance_cents"], 0, "{m}");
    assert!(
        g.check_invariants().is_empty(),
        "{:?}",
        g.check_invariants()
    );
}

/// `Game::found_firm` adds a firm with its start capital from the mint.
#[test]
fn a_firm_founded_while_running_can_act() {
    let mut g = new_game();
    let (id, ev) =
        sim::chain::testkit::found_firm(&mut g, "Staatspost", CityId(0), Cents(1_000_000));
    assert_eq!(id, FirmId(2));
    assert!(matches!(
        &ev[..],
        [Event::FirmFounded { .. }, Event::MoneyTransferred { .. }]
    ));
    assert_eq!(money_supply(&g)["balance_cents"], 0);
    assert!(g.check_invariants().is_empty());
}

/// A wound-up firm is turned down with `command.firm_liquidated`, for the
/// game's own commands too.
#[test]
fn a_liquidated_firm_cannot_act() {
    let mut g = new_game();
    sim::chain::testkit::liquidate(&mut g, FirmId(1));
    for (seq, (command, _)) in command_examples().into_iter().enumerate() {
        let name = command.name();
        let env = CommandEnvelope {
            version: COMMAND_VERSION,
            tick: g.tick(),
            firm: FirmId(1),
            seq: seq as u64,
            command,
        };
        match g.apply(&env) {
            CommandOutcome::Rejected { reject } => {
                assert_eq!(reject.code, RejectCode::CommandFirmLiquidated, "{name}")
            }
            CommandOutcome::Accepted { .. } => panic!("{name} was accepted"),
        }
    }
}
