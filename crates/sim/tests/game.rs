//! Simulation tests on a small world (setup `small_test`, 300 citizens).

use content::ContentSet;
use protocol::*;
use serde_json::json;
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

fn settings(seed: u64) -> GameSettings {
    GameSettings::new(seed, SetupId::new("small_test").unwrap())
}

fn new_game(seed: u64) -> Game {
    Game::new(settings(seed), content()).expect("game starts").0
}

fn run(game: &mut Game, ticks: u64) -> Vec<EventEnvelope> {
    (0..ticks).flat_map(|_| game.step()).collect()
}

fn day(game: &Game) -> u64 {
    game.clock().ticks_per_day
}

fn cmd(game: &Game, seq: u64, firm: u32, command: Command) -> CommandEnvelope {
    CommandEnvelope {
        version: COMMAND_VERSION,
        tick: game.tick(),
        firm: FirmId(firm),
        seq,
        command,
    }
}

fn buy(game: &Game, seq: u64) -> CommandEnvelope {
    cmd(
        game,
        seq,
        0,
        Command::VehicleBuy {
            model: VehicleModelId::new("postvan_a").unwrap(),
        },
    )
}

fn cash(game: &Game, firm: u32) -> i64 {
    game.query("firm.finances", &json!({"firm": firm})).unwrap()["cash_cents"]
        .as_i64()
        .unwrap()
}

#[test]
fn same_seed_same_world_different_seed_different_world() {
    let mut a = new_game(7);
    let mut b = new_game(7);
    let mut c = new_game(8);
    assert_eq!(a.checksum(), b.checksum());
    assert_ne!(a.checksum(), c.checksum());
    let ticks = day(&a);
    run(&mut a, ticks);
    run(&mut b, ticks);
    run(&mut c, ticks);
    assert_eq!(a.checksum(), b.checksum());
    assert_ne!(a.checksum(), c.checksum());
}

/// Fixed reference: the same seed, data and commands must give this checksum
/// on every operating system (spec: replay identical on two systems).
#[test]
fn golden_checksum() {
    let mut g = new_game(20261207);
    let env = buy(&g, 0);
    assert!(g.apply(&env).is_accepted());
    let ticks = day(&g) + 123;
    run(&mut g, ticks);
    assert_eq!(format!("{:016x}", g.checksum()), GOLDEN);
}
/// Covers simulation code and the data in content/ and balance/: a change to
/// either changes the value. Update it on purpose, never to make a red test green
/// without knowing why.
const GOLDEN: &str = "afa443a0088e3f0c";

#[test]
fn citizens_follow_their_daily_plan() {
    let mut g = new_game(3);
    let citizen = (0..300u32)
        .find(|&c| g.query("citizen.get", &json!({"citizen": c})).unwrap()["work"].is_u64())
        .expect("someone has a job");
    g.watch_citizens([CitizenId(citizen)]);
    let ticks = day(&g);
    let events = run(&mut g, ticks);
    let mine: Vec<&Event> = events
        .iter()
        .map(|e| &e.event)
        .filter(|e| matches!(e, Event::CitizenDeparted { citizen: c, .. } | Event::CitizenArrived { citizen: c, .. } if c.0 == citizen))
        .collect();
    // Day 0 is a workday: home -> work -> (shop ->) home.
    assert!(mine.len() >= 4, "{mine:?}");
    let mut pending: Option<(BuildingId, Tick)> = None;
    for (e, env) in mine.iter().zip(
        events
            .iter()
            .filter(|env| mine.iter().any(|m| std::ptr::eq(*m, &env.event))),
    ) {
        match e {
            Event::CitizenDeparted { to, arrival, .. } => pending = Some((*to, *arrival)),
            Event::CitizenArrived { at, .. } => {
                let (to, arrival) = pending.take().expect("arrival follows a departure");
                assert_eq!(*at, to);
                assert_eq!(env.tick, arrival);
            }
            _ => unreachable!(),
        }
    }
    assert!(matches!(
        mine.first(),
        Some(Event::CitizenDeparted {
            purpose: CitizenActivity::Work,
            ..
        })
    ));
    assert!(matches!(
        mine.last(),
        Some(Event::CitizenArrived {
            purpose: CitizenActivity::Home,
            ..
        })
    ));
    let city = g.query("city.overview", &json!({"city": 0})).unwrap();
    assert!(
        city["trips_today"]["walk"].as_u64().unwrap() > 0
            || city["trips_yesterday"]["walk"].as_u64().unwrap() > 0
    );
}

#[test]
fn unwatched_citizens_emit_no_events() {
    let mut g = new_game(3);
    let ticks = day(&g);
    let events = run(&mut g, ticks);
    assert!(events.iter().all(|e| !matches!(
        e.event,
        Event::CitizenDeparted { .. } | Event::CitizenArrived { .. }
    )));
}

#[test]
fn buying_vehicles_moves_money_and_rejects_when_broke() {
    let mut g = new_game(1);
    let start = cash(&g, 0);
    let price = content().vehicles[&VehicleModelId::new("postvan_a").unwrap()].price_cents;
    let mut bought = 0;
    for seq in 0..10 {
        let env = buy(&g, seq);
        match g.apply(&env) {
            CommandOutcome::Accepted { events } => {
                bought += 1;
                assert!(events.iter().all(|e| e.cause
                    == Cause::Command {
                        firm: FirmId(0),
                        seq
                    }));
                assert!(
                    events
                        .iter()
                        .any(|e| matches!(e.event, Event::VehiclePurchased { .. }))
                );
            }
            CommandOutcome::Rejected { reject } => {
                assert_eq!(reject.code, RejectCode::VehicleBuyInsufficientFunds);
                assert_eq!(reject.message_key, "reject-vehicle-buy-insufficient-funds");
                let before = g.checksum();
                // A rejection changes nothing.
                let again = buy(&g, 99);
                assert!(!g.apply(&again).is_accepted());
                assert_eq!(before, g.checksum());
                break;
            }
        }
    }
    assert_eq!(bought as i64, start / price);
    assert_eq!(cash(&g, 0), start - bought as i64 * price);
    let vehicles = g.query("firm.vehicles", &json!({"firm": 0})).unwrap();
    assert_eq!(vehicles["vehicles"].as_array().unwrap().len(), bought);
    assert!(g.check_invariants().is_empty());
}

#[test]
fn daily_maintenance_is_charged_and_money_is_conserved() {
    let mut g = new_game(2);
    let env = buy(&g, 0);
    assert!(g.apply(&env).is_accepted());
    let after_buy = cash(&g, 0);
    let ticks = day(&g) * 3;
    let events = run(&mut g, ticks);
    let maintenance =
        content().vehicles[&VehicleModelId::new("postvan_a").unwrap()].maintenance_cents_per_day;
    assert_eq!(cash(&g, 0), after_buy - 3 * maintenance);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e.event, Event::DayStarted { .. }))
            .count(),
        3
    );
    let supply = g.query("money.supply", &json!({})).unwrap();
    assert_eq!(supply["balance_cents"], 0);
    assert!(
        g.check_invariants().is_empty(),
        "{:?}",
        g.check_invariants()
    );
}

#[test]
fn price_tiers_and_bad_commands() {
    let mut g = new_game(4);
    let set = |tier: &str| Command::PriceSetTier {
        service: ServiceRef::Parcel(ParcelTierId::new("xs").unwrap()),
        tier: PriceTierId::new(tier).unwrap(),
    };
    let env = cmd(&g, 0, 0, set("cheap"));
    assert!(g.apply(&env).is_accepted());
    let prices = g.query("firm.prices", &json!({"firm": 0})).unwrap();
    assert!(
        prices["prices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["service"]["parcel"] == "xs" && p["tier"] == "cheap")
    );

    let reject_code = |g: &mut Game, env: CommandEnvelope| match g.apply(&env) {
        CommandOutcome::Rejected { reject } => reject.code,
        other => panic!("expected rejection, got {other:?}"),
    };
    let env = cmd(&g, 1, 0, set("luxury"));
    assert_eq!(
        reject_code(&mut g, env),
        RejectCode::PriceSetTierUnknownTier
    );
    let env = cmd(&g, 2, 5, set("cheap"));
    assert_eq!(reject_code(&mut g, env), RejectCode::UnknownFirm);
    let unknown_service = Command::PriceSetTier {
        service: ServiceRef::AddOn(AddOnId::new("teleport").unwrap()),
        tier: PriceTierId::new("cheap").unwrap(),
    };
    let env = cmd(&g, 3, 0, unknown_service);
    assert_eq!(
        reject_code(&mut g, env),
        RejectCode::PriceSetTierUnknownService
    );
    let mut old = cmd(&g, 4, 0, set("cheap"));
    old.version = 0;
    assert_eq!(reject_code(&mut g, old), RejectCode::UnsupportedVersion);
    let unknown_model = cmd(
        &g,
        5,
        0,
        Command::VehicleBuy {
            model: VehicleModelId::new("hovercraft").unwrap(),
        },
    );
    assert_eq!(
        reject_code(&mut g, unknown_model),
        RejectCode::VehicleBuyUnknownModel
    );
}

#[test]
fn save_and_load_continue_identically() {
    // A town at 7:30 in the morning: cars on the road and parked, people
    // on foot. Covers traffic, parking stands and walks as well, which had
    // tests of their own before (merged 10.12.2026).
    let mut s = settings(11);
    s.citizens = Some(3000);
    let mut a = Game::new(s, content()).expect("game starts").0;
    run(&mut a, 7 * 360 + 180);
    assert!(!a.trips().is_empty(), "cars on the road at 7:30");
    assert!(!a.walks().is_empty(), "people on foot at 7:30");
    let mut b = Game::load(&a.save(), content()).expect("loads");
    assert_eq!(a.checksum(), b.checksum());
    assert_eq!(a.state().cars.stand, b.state().cars.stand);
    let parking = |g: &Game| g.query("city.parking", &json!({"city": 0})).unwrap();
    // one hour of rush hour, then on past midnight into the next day
    for ticks in [360, day(&a) - 8 * 360 + 180] {
        run(&mut a, ticks);
        run(&mut b, ticks);
        assert_eq!(a.checksum(), b.checksum());
        assert_eq!(parking(&a), parking(&b));
    }
    assert!(b.check_invariants().is_empty());
}

#[test]
fn queries_respect_visibility_and_report_errors() {
    let mut s = settings(6);
    s.firms = 2;
    let (g, events) = Game::new(s, content()).unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e.event, Event::FirmFounded { .. }))
            .count(),
        2
    );
    assert!(
        g.query("firm.finances", &json!({"firm": 1, "viewer": 1}))
            .is_ok()
    );
    assert_eq!(
        g.query("firm.finances", &json!({"firm": 1, "viewer": 0})),
        Err(QueryError::NotVisible(0))
    );
    assert!(matches!(
        g.query("firm.finances", &json!({"firm": 9})),
        Err(QueryError::NotFound { .. })
    ));
    // Vehicles and prices are public: a foreign viewer may see them.
    for q in ["firm.vehicles", "firm.prices"] {
        assert!(g.query(q, &json!({"firm": 0, "viewer": 1})).is_ok(), "{q}");
    }
    // A viewer firm that does not exist is rejected on every query.
    for q in [
        "firm.finances",
        "firm.vehicles",
        "firm.prices",
        "world.summary",
    ] {
        assert_eq!(
            g.query(q, &json!({"firm": 0, "viewer": 7})),
            Err(QueryError::NotFound {
                kind: "firm",
                id: 7
            }),
            "{q}"
        );
    }
    assert!(matches!(
        g.query("nope", &json!({})),
        Err(QueryError::Unknown(_))
    ));
    // Every catalogued query answers; an example may name a thing that a
    // new game does not have yet (a shipment), which is "not found".
    for q in protocol::catalog::QUERIES {
        let args: serde_json::Value = serde_json::from_str(q.example_args).unwrap();
        match g.query(&format!("query.{}", q.name), &args) {
            Ok(_) | Err(QueryError::NotFound { .. }) => {}
            Err(e) => panic!("{}: {e}", q.name),
        }
    }
}

#[test]
fn citizens_live_in_homes_of_their_wealth_level() {
    let c = content();
    let (g, _) = Game::new(settings(4), c.clone()).unwrap();
    let st = g.state();
    let types: Vec<&content::Building> = c.buildings.values().collect();
    let mut per_class = [0u64; 3];
    for i in 0..st.citizens.len() {
        let home = &st.buildings[st.citizens.home[i] as usize];
        let wealth = types[home.type_index as usize]
            .wealth
            .expect("home has wealth");
        assert_eq!(wealth.index(), st.citizens.class[i] as usize, "citizen {i}");
        per_class[wealth.index()] += 1;
    }
    // Shares follow balance/citizens.ron (rounding rest goes to the poor).
    let shares = c.balance.citizens.class_share_permille;
    let n = st.citizens.len() as u64;
    for k in 1..3 {
        let expected = n * u64::from(shares[k]) / 1000;
        assert!(
            per_class[k].abs_diff(expected) <= st.cities.len() as u64,
            "{per_class:?}"
        );
    }
}

#[test]
fn city_buildings_list_every_building_of_the_city_once() {
    let g = new_game(7);
    let summary = g.query("perf.counts", &json!({})).unwrap();
    let total = summary["buildings"].as_u64().unwrap();
    let mut seen = 0;
    let cities = g.query("city.list", &json!({})).unwrap();
    for c in cities["cities"].as_array().unwrap() {
        let list = g
            .query("city.buildings", &json!({"city": c["city"]}))
            .unwrap();
        for b in list["buildings"].as_array().unwrap() {
            assert_eq!(b["face"], c["face"]);
            assert!(b["type"].as_str().is_some_and(|t| !t.is_empty()));
            let (dx, dy) = (
                b["x"].as_i64().unwrap() - c["x"].as_i64().unwrap(),
                b["y"].as_i64().unwrap() - c["y"].as_i64().unwrap(),
            );
            assert!(
                dx.abs() < 5000 && dy.abs() < 5000,
                "building far from its city"
            );
            seen += 1;
        }
    }
    assert_eq!(seen, total);
    assert!(g.query("city.buildings", &json!({"city": 99})).is_err());
}

fn markets_game(seed: u64) -> Game {
    let s = GameSettings::new(seed, SetupId::new("markets_test").unwrap());
    Game::new(s, content()).expect("game starts").0
}

fn license_buy(game: &Game, seq: u64, country: u16) -> CommandEnvelope {
    cmd(
        game,
        seq,
        0,
        Command::LicenseBuy {
            country: CountryId(country),
        },
    )
}

fn reject_of(outcome: CommandOutcome) -> RejectCode {
    match outcome {
        CommandOutcome::Rejected { reject } => reject.code,
        CommandOutcome::Accepted { .. } => panic!("command was accepted"),
    }
}

fn status(game: &Game, country: usize) -> serde_json::Value {
    game.query("firm.licenses", &json!({"firm": 0})).unwrap()["countries"][country].clone()
}

#[test]
fn licences_are_sold_only_abroad_in_open_markets() {
    let b = &content().balance.licenses;
    // Closed markets in the standard small world.
    let mut closed = new_game(3);
    let env = license_buy(&closed, 0, 1);
    assert_eq!(
        reject_of(closed.apply(&env)),
        RejectCode::LicenseBuyMarketClosed
    );
    assert_eq!(status(&closed, 1)["status"], "closed");

    let mut g = markets_game(3);
    assert_eq!(status(&g, 0)["status"], "home");
    let env = license_buy(&g, 0, 0);
    assert_eq!(reject_of(g.apply(&env)), RejectCode::LicenseBuyHomeCountry);
    let env = license_buy(&g, 1, 99);
    assert_eq!(
        reject_of(g.apply(&env)),
        RejectCode::LicenseBuyUnknownCountry
    );

    let start = cash(&g, 0);
    let env = license_buy(&g, 2, 1);
    let CommandOutcome::Accepted { events } = g.apply(&env) else {
        panic!("licence not bought")
    };
    assert!(events.iter().any(|e| matches!(
        e.event,
        Event::MoneyTransferred {
            to: Account::Country(CountryId(1)),
            reason: MoneyReason::LicensePurchase,
            ..
        }
    )));
    assert_eq!(cash(&g, 0), start - b.base_price_cents);
    assert_eq!(status(&g, 1)["status"], "licensed");
    let env = license_buy(&g, 3, 1);
    assert_eq!(
        reject_of(g.apply(&env)),
        RejectCode::LicenseBuyAlreadyLicensed
    );

    // Fees are paid every interval and the money stays in the system.
    let days = u64::from(b.fee_interval_days) * 2;
    let ticks = day(&g) * days;
    let events = run(&mut g, ticks);
    let fees = events
        .iter()
        .filter(|e| {
            matches!(
                e.event,
                Event::MoneyTransferred {
                    reason: MoneyReason::LicenseFee,
                    ..
                }
            )
        })
        .count();
    assert_eq!(fees, 2);
    assert_eq!(cash(&g, 0), start - b.base_price_cents - 2 * b.fee_cents);
    let supply = g.query("money.supply", &json!({})).unwrap();
    assert_eq!(supply["balance_cents"], 0);
    assert_eq!(
        supply["countries_cents"],
        b.base_price_cents + 2 * b.fee_cents
    );
    assert!(g.check_invariants().is_empty());
}

/// Customs and rights through the queries: one clearance per shipment,
/// handover while the state post works, no route where it is gone, own
/// delivery and the shorter time with a licence.
#[test]
fn customs_clears_once_and_rights_follow_the_licence() {
    let b = &content().balance.customs;
    let plan = |g: &Game, path: &[u16], mode: &str| {
        g.query(
            "customs.plan",
            &json!({"path": path, "mode": mode, "tier": "m", "firm": 0}),
        )
        .unwrap()
    };
    let rights = |g: &Game, country: usize| {
        g.query("firm.rights", &json!({"firm": 0})).unwrap()["countries"][country].clone()
    };

    // State posts at work: pass through, hand over at the foreign post office.
    let closed = new_game(3);
    assert_eq!(rights(&closed, 0)["delivery"], "own");
    assert_eq!(rights(&closed, 1)["delivery"], "handover");
    assert_eq!(rights(&closed, 1)["transit"], true);
    assert_eq!(plan(&closed, &[0, 1], "road")["delivery"], "handover");

    let mut g = markets_game(3);
    let rates = g.query("customs.rates", &json!({})).unwrap();
    let fee = |country: usize, tier: usize| {
        rates["countries"][country]["fees"][tier]["fee_cents"]
            .as_i64()
            .unwrap()
    };
    for c in 0..rates["countries"].as_array().unwrap().len() {
        assert!(
            (1..6).all(|t| fee(c, t - 1) <= fee(c, t)),
            "fees rise with the tier"
        );
    }

    // Home: no customs at all. Abroad without a licence and without a
    // state post: no delivery route.
    assert_eq!(plan(&g, &[0, 0], "sea")["fee_cents"], 0);
    assert_eq!(plan(&g, &[0], "road")["steps"].as_array().unwrap().len(), 0);
    let p = plan(&g, &[0, 1], "road");
    assert_eq!(p["delivery"], "no_route");
    assert_eq!(p["minutes"], b.road_minutes);
    assert_eq!(p["fee_cents"], fee(1, 3));
    assert_eq!(rights(&g, 1)["standing"], "foreign");
    assert_eq!(rights(&g, 1)["own_terminal"], false);

    // Rail, ship and plane take their own time at the place they arrive.
    assert_eq!(plan(&g, &[0, 1], "rail")["minutes"], b.rail_minutes);
    assert_eq!(plan(&g, &[0, 1], "sea")["minutes"], b.sea_minutes);
    assert_eq!(plan(&g, &[0, 1], "air")["minutes"], b.air_minutes);

    // With a licence the firm delivers itself and clears faster; the fee stays.
    let env = license_buy(&g, 0, 1);
    assert!(g.apply(&env).is_accepted());
    let p = plan(&g, &[0, 1], "road");
    assert_eq!(p["delivery"], "own");
    assert_eq!(
        p["minutes"],
        (b.road_minutes * b.trusted_time_permille).div_ceil(1000)
    );
    assert_eq!(p["fee_cents"], fee(1, 3));
    assert_eq!(rights(&g, 1)["standing"], "licensed");

    // Bad arguments are refused, other firms see nothing.
    assert!(
        g.query(
            "customs.plan",
            &json!({"path": [], "mode": "road", "tier": "m"})
        )
        .is_err()
    );
    assert!(
        g.query(
            "customs.plan",
            &json!({"path": [0, 99], "mode": "road", "tier": "m"})
        )
        .is_err()
    );
    assert!(
        g.query(
            "customs.plan",
            &json!({"path": [0, 1], "mode": "bike", "tier": "m"})
        )
        .is_err()
    );
    assert!(
        g.query(
            "customs.plan",
            &json!({"path": [0, 1], "mode": "road", "tier": "xxl"})
        )
        .is_err()
    );
    assert!(g.check_invariants().is_empty());
}

#[test]
fn unpaid_fees_revoke_the_licence_and_rebuying_costs_more() {
    let b = content().balance.licenses.clone();
    let mut g = markets_game(5);
    let env = license_buy(&g, 0, 1);
    assert!(g.apply(&env).is_accepted());
    // Spend the rest on vans; their upkeep soon leaves nothing for the fee.
    let mut seq = 1;
    while g.apply(&buy(&g, seq)).is_accepted() {
        seq += 1;
    }
    let mut events = Vec::new();
    for _ in 0..120 {
        let ticks = day(&g);
        events.extend(run(&mut g, ticks));
        if events
            .iter()
            .any(|e| matches!(e.event, Event::LicenseRevoked { .. }))
        {
            break;
        }
    }
    assert!(cash(&g, 0) < b.fee_cents);
    let warned = events
        .iter()
        .filter(|e| {
            matches!(
                e.event,
                Event::LicenseWarned {
                    issue: LicenseIssue::UnpaidFee,
                    ..
                }
            )
        })
        .count() as u32;
    assert!(warned >= b.missed_fees_to_revoke);
    let revoked = events
        .iter()
        .find_map(|e| match e.event {
            Event::LicenseRevoked {
                issue,
                locked_until_day,
                ..
            } => Some((issue, locked_until_day)),
            _ => None,
        })
        .expect("licence revoked");
    assert_eq!(revoked.0, LicenseIssue::UnpaidFee);
    let s = status(&g, 1);
    assert_eq!(s["status"], "locked");
    assert_eq!(s["revocations"], 1);
    let surcharged = b.base_price_cents
        + b.base_price_cents * i64::from(b.surcharge_permille_per_revocation) / 1000;
    assert_eq!(s["price_cents"], surcharged);

    // Locked: no purchase, and no money from nowhere.
    let env = license_buy(&g, 100, 1);
    assert_eq!(reject_of(g.apply(&env)), RejectCode::LicenseBuyLocked);
    let supply = g.query("money.supply", &json!({})).unwrap();
    assert_eq!(supply["balance_cents"], 0);
    assert!(g.check_invariants().is_empty());

    // After the lockout the licence is for sale again, at the higher price.
    let ticks = day(&g) * u64::from(b.lockout_days);
    run(&mut g, ticks);
    assert_eq!(status(&g, 1)["status"], "available");
    let env = license_buy(&g, 101, 1);
    assert_eq!(
        reject_of(g.apply(&env)),
        RejectCode::LicenseBuyInsufficientFunds
    );
}

/// Buying a van turns cash into a vehicle: the company value stays, the
/// balance sheet adds up, and the ranking shows foreign firms without parts.
#[test]
fn balance_sheet_and_ranking() {
    let mut s = settings(11);
    s.firms = 5;
    let mut g = Game::new(s, content()).unwrap().0;
    let value = |g: &Game, f: u32| {
        g.query("firm.balance_sheet", &json!({"firm": f})).unwrap()["equity_cents"]
            .as_i64()
            .unwrap()
    };
    let before = value(&g, 0);
    assert!(g.apply(&buy(&g, 0)).is_accepted());
    let sheet = g.query("firm.balance_sheet", &json!({"firm": 0})).unwrap();
    assert_eq!(sheet["equity_cents"].as_i64().unwrap(), before);
    assert_eq!(
        sheet["assets_cents"].as_i64().unwrap(),
        sheet["cash_cents"].as_i64().unwrap() + sheet["vehicles_value_cents"].as_i64().unwrap()
    );
    assert_eq!(sheet["liabilities_cents"], 0);
    assert_eq!(
        g.query("firm.balance_sheet", &json!({"firm": 0, "viewer": 1})),
        Err(QueryError::NotVisible(1))
    );

    // Equal scores: firm order decides; the viewer's own place comes extra.
    let r = g.query("firm.ranking", &json!({"viewer": 4})).unwrap();
    let top = r["top"].as_array().unwrap();
    assert_eq!(top.len(), 3);
    assert_eq!(r["firms"], 5);
    for (i, e) in top.iter().enumerate() {
        assert_eq!(e["rank"], i + 1);
        assert!(e.get("parts").is_none(), "foreign parts are private");
    }
    assert_eq!(r["own"]["firm"], 4);
    assert_eq!(r["own"]["rank"], 5);
    let parts = &r["own"]["parts"];
    assert_eq!(parts["pace_permille"], 1000);
    assert_eq!(parts["avg_delivery_minutes"], json!(null));
    assert_eq!(
        r["own"]["score"].as_i64().unwrap(),
        parts["value_points"].as_i64().unwrap()
    );

    // The van loses value over time, so firm 0 falls behind the others.
    let ticks = day(&g) * 3;
    run(&mut g, ticks);
    assert!(value(&g, 0) < before);
    let r = g.query("firm.ranking", &json!({"top": 5})).unwrap();
    assert_eq!(r["top"][4]["firm"], 0);
    assert!(
        r["top"][0].get("parts").is_some(),
        "no viewer sees everything"
    );
    assert_eq!(r["own"], json!(null));
}

/// The sun travels round the planet (Keith, 07.12.2026): every city lives
/// on its own local time, and citizens go to work by it.
#[test]
fn citizens_keep_the_local_time_of_their_city() {
    // Find a small world whose two cities lie in different time zones.
    let (mut g, offsets) = (1..40)
        .map(|seed| {
            let g = new_game(seed);
            let list = g.query("city.list", &json!({})).unwrap();
            let offsets: Vec<i64> = list["cities"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["utc_offset_minutes"].as_i64().unwrap())
                .collect();
            (g, offsets)
        })
        .find(|(_, o)| o.iter().any(|&m| m != o[0]))
        .expect("some seed spreads the cities over time zones");
    assert_eq!(offsets[0], 0, "world time is the time of the first city");
    assert!(offsets.iter().all(|m| m % 60 == 0 && m.abs() <= 720));
    let clock = g.clock().clone();
    // Local clock in city.list follows the offset.
    let list = g.query("city.list", &json!({})).unwrap();
    for (c, off) in list["cities"].as_array().unwrap().iter().zip(&offsets) {
        let local =
            c["local"]["hour"].as_i64().unwrap() * 60 + c["local"]["minute"].as_i64().unwrap();
        assert_eq!(local, off.rem_euclid(1440), "{c}");
    }
    g.watch_all_citizens(true);
    let city_of: Vec<i64> = (0..g.state().citizens.len() as u64)
        .map(|c| {
            g.query("citizen.get", &json!({"citizen": c})).unwrap()["city"]
                .as_i64()
                .unwrap()
        })
        .collect();
    // ways take street time now: red lights and jams in the rush hour make
    // some late; seven in eight arrive within the window and a little margin
    // (a wrong time zone shifts a sixth or more out of it)
    let earliest = 360 - 15;
    let latest = 360 + 180 + 30;
    let mut checked = [0u32; 2];
    let mut outside = 0u32;
    // Day 0 is cut short in cities ahead of world time; look from day 1 on.
    let ticks = 3 * day(&g);
    for env in run(&mut g, ticks) {
        let Event::CitizenArrived {
            citizen,
            purpose: CitizenActivity::Work,
            ..
        } = env.event
        else {
            continue;
        };
        let city = city_of[citizen.0 as usize] as usize;
        let minute = env.tick.0 * clock.seconds_per_tick / 60;
        let local_minute = (minute as i64 + offsets[city]).rem_euclid(1440);
        let local_day = (minute as i64 + offsets[city]).div_euclid(1440);
        if local_day < 1 {
            continue;
        }
        assert!(
            (earliest - 60..=latest + 240).contains(&local_minute),
            "citizen {} in city {city} arrived at work at local minute {local_minute}",
            citizen.0
        );
        outside += u32::from(!(earliest..=latest).contains(&local_minute));
        checked[usize::from(offsets[city] != offsets[0])] += 1;
    }
    assert!(checked.iter().all(|&n| n > 0), "{checked:?}");
    let all: u32 = checked.iter().sum();
    assert!(outside * 8 <= all, "{outside} of {all} outside the window");
}

/// Every car belongs to a citizen and goes where its owner goes (Keith,
/// 08.12.2026): parked at home at night, at work during the shift, on the
/// road only with its owner.
#[test]
fn cars_belong_to_citizens_and_go_with_them() {
    let mut g = new_game(5);
    let cars = |g: &Game| {
        (0..g.state().cities.len() as u64)
            .flat_map(|city| {
                g.query("city.cars", &json!({"city": city})).unwrap()["cars"]
                    .as_array()
                    .unwrap()
                    .clone()
            })
            .collect::<Vec<_>>()
    };
    let start = cars(&g);
    assert!(!start.is_empty(), "some citizens own a car");
    // At the start every car stands at its owner's home.
    for car in &start {
        let owner = g
            .query("citizen.get", &json!({"citizen": car["owner"]}))
            .unwrap();
        assert_eq!(owner["car"], car["car"]);
        assert_eq!(owner["travel_mode"], json!("car"));
        assert_eq!(car["parked_at"], owner["home"], "{car}");
    }
    // Citizens without a car never drive.
    let drivers: Vec<u64> = start.iter().map(|c| c["owner"].as_u64().unwrap()).collect();
    g.watch_all_citizens(true);
    let mut seen_at_work = false;
    let mut seen_driving = false;
    for _ in 0..day(&g) {
        for env in g.step() {
            match env.event {
                Event::CitizenDeparted { citizen, mode, .. } => {
                    assert_eq!(
                        mode == TravelMode::Car,
                        drivers.contains(&u64::from(citizen.0)),
                        "citizen {} drove without a car or walked away from it",
                        citizen.0
                    );
                }
                Event::CitizenArrived {
                    citizen,
                    at,
                    purpose: CitizenActivity::Work,
                } if drivers.contains(&u64::from(citizen.0)) => {
                    seen_at_work = true;
                    let c = g
                        .query("citizen.get", &json!({"citizen": citizen.0}))
                        .unwrap();
                    let car = cars(&g).into_iter().find(|x| x["car"] == c["car"]).unwrap();
                    assert_eq!(car["parked_at"], json!(at.0), "the car is parked at work");
                }
                _ => {}
            }
        }
        if g.tick().0.is_multiple_of(60) {
            seen_driving |= cars(&g).iter().any(|c| c.get("driving").is_some());
            assert!(
                g.check_invariants().is_empty(),
                "{:?}",
                g.check_invariants()
            );
        }
    }
    assert!(seen_at_work && seen_driving);
    // Back home at the end of the day... and the self-check agrees.
    assert!(
        g.check_invariants().is_empty(),
        "{:?}",
        g.check_invariants()
    );
}

#[test]
fn citizen_profile_names_home_work_and_what_is_missing() {
    let g = new_game(3);
    let worker = (0..300u32)
        .find(|&c| g.query("citizen.get", &json!({"citizen": c})).unwrap()["work"].is_u64())
        .expect("someone has a job");
    let p = g.query("citizen.profile", &json!({"citizen": worker})).unwrap();
    let get = g.query("citizen.get", &json!({"citizen": worker})).unwrap();
    assert_eq!(p["home"]["building"], get["home"]);
    assert_eq!(p["work"]["building"], get["work"]);
    assert_eq!(p["class"], get["class"]);
    assert_eq!(p["home"]["kind"], json!("Home"), "{p}");
    assert!(p["home"]["name_key"].as_str().unwrap().starts_with("building-"));
    assert!(!p["home"]["city_name"].as_str().unwrap().is_empty());
    assert!(!p["given_name"].as_str().unwrap().is_empty());
    assert!(p["family_name"].as_str().unwrap().chars().next().unwrap().is_uppercase());
    // even ids are women, as the client's figure models
    assert_eq!(p["sex"], json!(if worker % 2 == 0 { "female" } else { "male" }));
    // no shipments and no loyalty in the game yet: shown empty, never made up
    assert!(p["parcels"].is_null() && p["loyalty"].is_null());
    assert_eq!(p["missing"], json!(["parcels", "loyalty"]));
    // the same seed gives the same names; names vary between citizens
    let again = new_game(3).query("citizen.profile", &json!({"citizen": worker})).unwrap();
    assert_eq!(again["family_name"], p["family_name"]);
    let names: std::collections::HashSet<String> = (0..50u32)
        .map(|c| {
            let q = g.query("citizen.profile", &json!({"citizen": c})).unwrap();
            format!("{} {}", q["given_name"], q["family_name"])
        })
        .collect();
    assert!(names.len() > 40, "{}", names.len());
    assert!(g.query("citizen.profile", &json!({"citizen": 999_999})).is_err());
}

#[test]
fn buildings_have_street_addresses_and_list_their_residents() {
    let g = new_game(3);
    let citizen = 3u32;
    let p = g.query("citizen.profile", &json!({"citizen": citizen})).unwrap();
    let address = &p["home"]["address"];
    assert!(address["number"].as_u64().unwrap() >= 1, "{p}");
    assert!(!address["street"].as_str().unwrap().is_empty());
    let home = p["home"]["building"].as_u64().unwrap();
    let b = g.query("building.profile", &json!({"building": home})).unwrap();
    assert!(b["residents"].as_array().unwrap().iter().any(|r| r["citizen"] == json!(citizen)), "{b}");
    assert!(b["residents"].as_array().unwrap().len() as u64 <= b["residents_max"].as_u64().unwrap());
    // no two homes of the town share street and number
    let mut seen = std::collections::HashMap::new();
    let list = g.query("city.buildings", &json!({"city": 0})).unwrap();
    for b in list["buildings"].as_array().unwrap().iter().filter(|b| b["kind"] == json!("Home")) {
        let id = b["building"].as_u64().unwrap();
        let v = g.query("building.profile", &json!({"building": id})).unwrap();
        assert!(!v["address"].is_null(), "home {id} has no address");
        let key = (v["address"]["street"].to_string(), v["address"]["number"].as_u64().unwrap());
        assert!(seen.insert(key.clone(), id).is_none(), "{key:?} given twice");
    }
    assert!(seen.len() > 10);
    assert!(g.query("building.profile", &json!({"building": 999_999})).is_err());
}
