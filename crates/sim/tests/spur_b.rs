//! Track B of the shipment chain: sites, rent, roles, hours and staff
//! (`docs/specs/sendungskette-abnahme/spur-b.md`). Every test starts from the
//! test world `chain_city` (TB) and runs at most two game days.

use content::ContentSet;
use protocol::chain::{RentKind, Shift};
use protocol::{
    Account, BuildingId, COMMAND_VERSION, CityId, Command, CommandEnvelope, CommandOutcome, Event,
    EventEnvelope, FirmId, MoneyReason, PostId, RejectCode, SiteId,
};
use serde_json::{Value, json};
use sim::Game;
use sim::chain::site::testkit as tk;
use sim::chain::testkit::World;
use std::sync::{Arc, OnceLock};

const F1: FirmId = FirmId(0);
const F2: FirmId = FirmId(1);

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| Arc::new(ContentSet::load_repo_default().expect("valid content").content))
        .clone()
}

/// TB: the one-town world with two firms.
fn tb() -> Game {
    World::City.game(2, content()).expect("chain_city")
}

fn send(g: &mut Game, firm: FirmId, command: Command) -> CommandOutcome {
    let env = CommandEnvelope {
        version: COMMAND_VERSION,
        tick: g.tick(),
        firm,
        seq: 0,
        command,
    };
    g.apply(&env)
}

fn accepted(o: CommandOutcome) -> Vec<EventEnvelope> {
    match o {
        CommandOutcome::Accepted { events } => events,
        CommandOutcome::Rejected { reject } => panic!("rejected: {reject:?}"),
    }
}

fn rejected(o: CommandOutcome) -> (RejectCode, Value) {
    match o {
        CommandOutcome::Rejected { reject } => {
            let mut v = serde_json::to_value(&reject).unwrap();
            // plain values of the arguments: {"why": "taken"}
            if let Some(args) = v["args"].as_object_mut() {
                for a in args.values_mut() {
                    if let Some(inner) = a.as_object().and_then(|o| o.values().next()).cloned() {
                        *a = inner;
                    }
                }
            }
            (reject.code, v)
        }
        CommandOutcome::Accepted { events } => panic!("accepted: {events:?}"),
    }
}

fn info(g: &Game, site: SiteId) -> Value {
    g.query("site.info", &json!({"site": site})).expect("site.info")
}

/// Buildings of one type in town 0, by id.
fn of_type(g: &Game, ty: &str) -> Vec<BuildingId> {
    let v = g.query("city.buildings", &json!({"city": 0})).unwrap();
    v["buildings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == ty)
        .map(|b| BuildingId(b["building"].as_u64().unwrap() as u32))
        .collect()
}

fn kiosk(g: &Game) -> BuildingId {
    of_type(g, "shop_kiosk")[0]
}

/// A shop (not a kiosk) in town 0.
fn shop(g: &Game, n: usize) -> BuildingId {
    let v = g.query("city.buildings", &json!({"city": 0})).unwrap();
    let shops: Vec<BuildingId> = v["buildings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| {
            let t = b["type"].as_str().unwrap();
            t.starts_with("shop_") && t != "shop_kiosk"
        })
        .map(|b| BuildingId(b["building"].as_u64().unwrap() as u32))
        .collect();
    shops[n]
}

fn rent(g: &mut Game, firm: FirmId, building: BuildingId, kind: RentKind) -> SiteId {
    accepted(send(g, firm, Command::SiteRent { building, kind }))
        .iter()
        .find_map(|e| match e.event {
            Event::SiteRented { site, .. } => Some(site),
            _ => None,
        })
        .expect("site.rented")
}

fn cash(g: &Game, firm: FirmId) -> i64 {
    g.state().ledger.balance(&Account::Firm(firm)).0
}

fn run_days(g: &mut Game, days: u64) -> Vec<EventEnvelope> {
    let ticks = g.clock().ticks_per_day * days;
    (0..ticks).flat_map(|_| g.step()).collect()
}

fn hire(g: &mut Game, firm: FirmId, site: SiteId, post: u32) -> CommandOutcome {
    send(
        g,
        firm,
        Command::StaffHire {
            site,
            post: PostId(post),
            shift: Shift {
                start_minute: 0,
                minutes: 1,
                weekdays: 1,
            },
        },
    )
}

/// A rented empty shop with one counter fitted, as A2 of SB1.
fn post_shop(g: &mut Game, firm: FirmId) -> (SiteId, BuildingId) {
    let b = shop(g, 0);
    tk::with_vacant_shop(g, b);
    let site = rent(g, firm, b, RentKind::Shop);
    tk::with_contents(g, site, tk::post_shop(1, 40));
    (site, b)
}

#[test]
fn b12_a_counter_in_a_kiosk_costs_nothing_and_accepts() {
    let mut g = tb();
    let before = cash(&g, F1);
    let k = kiosk(&g);
    let site = rent(&mut g, F1, k, RentKind::Counter);
    let v = info(&g, site);
    assert_eq!(v["kind"], "rented_counter");
    assert_eq!(v["roles"], json!(["acceptance"]));
    assert_eq!(v["store_capacity"], json!(sim::chain::site::rules().kiosk_store_cells));
    assert_eq!(v["hours"], json!(sim::chain::site::rules().operator_hours));
    assert_eq!(v["building"], json!(k));
    assert_eq!(cash(&g, F1), before);
}

#[test]
fn b14_b15_operator_staff_serve_and_the_firm_cannot_hire() {
    let mut g = tb();
    let k = kiosk(&g);
    let site = rent(&mut g, F1, k, RentKind::Counter);
    let posts = info(&g, site)["posts"].as_array().unwrap().clone();
    assert!(!posts.is_empty());
    for p in &posts {
        let who = p["citizen"].as_u64().expect("operator staff");
        assert_eq!(g.state().citizens.work[who as usize], k.0);
    }
    let (code, v) = rejected(hire(&mut g, F1, site, 0));
    assert_eq!(code, RejectCode::StaffHirePostTaken);
    assert_eq!(v["args"]["why"], "operator_post", "{v}");
    // no wage, no rent for a rented counter
    let before = cash(&g, F1);
    let events = run_days(&mut g, 1);
    assert_eq!(cash(&g, F1), before);
    assert!(!events.iter().any(|e| matches!(&e.event,
        Event::MoneyTransferred { from: Account::Firm(f), .. } if *f == F1)));
}

#[test]
fn b16_b17_one_counter_per_kiosk_and_only_shops() {
    let mut g = tb();
    let k = kiosk(&g);
    rent(&mut g, F1, k, RentKind::Counter);
    let sum = g.checksum();
    let (code, v) = rejected(send(&mut g, F2, Command::SiteRent { building: k, kind: RentKind::Counter }));
    assert_eq!((code, &v["args"]["why"]), (RejectCode::SiteRentNotForRent, &json!("taken")));
    let home = of_type(&g, "home_house_poor")[0];
    let (_, v) = rejected(send(&mut g, F2, Command::SiteRent { building: home, kind: RentKind::Counter }));
    assert_eq!(v["args"]["why"], "not_rentable");
    let (_, v) = rejected(send(&mut g, F2, Command::SiteRent { building: BuildingId(999_999), kind: RentKind::Counter }));
    assert_eq!(v["args"]["why"], "unknown_building");
    assert_eq!(g.checksum(), sum);
}

#[test]
fn b19_b20_b21_an_empty_shop_pays_rent_every_day() {
    let mut g = tb();
    let busy = shop(&g, 0);
    let (_, v) = rejected(send(&mut g, F1, Command::SiteRent { building: busy, kind: RentKind::Shop }));
    assert_eq!(v["args"]["why"], "occupied");

    tk::with_vacant_shop(&mut g, busy);
    let site = rent(&mut g, F1, busy, RentKind::Shop);
    let v = info(&g, site);
    assert_eq!(v["kind"], "rented_shop");
    assert_eq!(v["roles"], json!([]));
    let area = v["area_m2"].as_i64().unwrap();
    let day_rent = sim::chain::site::rules().shop_rent_cents_per_m2_day * area;

    let events = run_days(&mut g, 2);
    let rents: Vec<i64> = events
        .iter()
        .filter_map(|e| match &e.event {
            Event::MoneyTransferred { from: Account::Firm(f), amount, reason: MoneyReason::Rent, .. } if *f == F1 => Some(amount.0),
            _ => None,
        })
        .collect();
    assert_eq!(rents, vec![day_rent, day_rent]);
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b24_the_first_day_of_rent_must_be_there() {
    let mut g = tb();
    let b = shop(&g, 0);
    tk::with_vacant_shop(&mut g, b);
    tk::with_cash(&mut g, F1, 1);
    let sum = g.checksum();
    let (code, _) = rejected(send(&mut g, F1, Command::SiteRent { building: b, kind: RentKind::Shop }));
    assert_eq!(code, RejectCode::SiteRentInsufficientFunds);
    assert_eq!(g.checksum(), sum);
}

#[test]
fn b65_b67_b70_staff_are_citizens_out_of_work_and_get_a_wage() {
    let mut g = tb();
    let (site, b) = post_shop(&mut g, F1);
    let v = info(&g, site);
    assert_eq!(v["roles"], json!(["acceptance"]));
    assert!(v["posts"][0]["citizen"].is_null());
    let jobless = |g: &Game| g.state().citizens.work.iter().filter(|&&w| w == u32::MAX).count();
    let before = jobless(&g);

    let events = accepted(hire(&mut g, F1, site, 0));
    let who = events
        .iter()
        .find_map(|e| match e.event {
            Event::StaffHired { citizen, .. } => Some(citizen),
            _ => None,
        })
        .expect("staff.hired");
    assert_eq!(g.state().citizens.work[who.index()], b.0);
    assert_eq!(jobless(&g), before - 1);
    assert_eq!(info(&g, site)["posts"][0]["citizen"], json!(who));

    let (code, _) = rejected(hire(&mut g, F1, site, 0));
    assert_eq!(code, RejectCode::StaffHirePostTaken);
    let (_, v) = rejected(hire(&mut g, F1, site, 99));
    assert_eq!(v["args"]["why"], "unknown_post");
    let (_, v) = rejected(hire(&mut g, F2, site, 1));
    assert_eq!(v["args"]["why"], "not_your_site");

    let wealth = g.state().citizens.wealth_cents[who.index()];
    let events = run_days(&mut g, 1);
    let wage = sim::chain::site::rules().counter_wage_cents_per_day;
    let wages = events
        .iter()
        .filter(|e| matches!(&e.event, Event::MoneyTransferred { reason: MoneyReason::Wage, to: Account::Citizen(c), .. } if *c == who))
        .count();
    assert_eq!(wages, 1);
    assert_eq!(g.state().citizens.wealth_cents[who.index()], wealth + wage);
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b71_long_hours_give_more_posts() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    let posts = |g: &Game| info(g, site)["posts"].as_array().unwrap().len();
    let shift = g.content().balance.citizens.shift_minutes as u16;
    for (minutes, want) in [(shift, 1), (shift + 1, 2), (2 * shift, 2)] {
        accepted(send(&mut g, F1, Command::SiteSetHours {
            site,
            hours: vec![Shift { start_minute: 360, minutes, weekdays: 0x1f }],
        }));
        assert_eq!(posts(&g), want, "{minutes} minutes");
    }
}

#[test]
fn b44_the_operator_keeps_his_hours() {
    let mut g = tb();
    let k = kiosk(&g);
    let site = rent(&mut g, F1, k, RentKind::Counter);
    let hours = vec![Shift { start_minute: 0, minutes: 1440, weekdays: 0x7f }];
    let (code, v) = rejected(send(&mut g, F1, Command::SiteSetHours { site, hours: hours.clone() }));
    assert_eq!((code, &v["args"]["why"]), (RejectCode::SiteSetHoursBadHours, &json!("operator_hours")));
    let (shop_site, _) = post_shop(&mut g, F1);
    accepted(send(&mut g, F1, Command::SiteSetHours { site: shop_site, hours: hours.clone() }));
    assert_eq!(info(&g, shop_site)["hours"], json!(hours));
    let bad = vec![Shift { start_minute: 0, minutes: 0, weekdays: 1 }];
    let (code, _) = rejected(send(&mut g, F1, Command::SiteSetHours { site: shop_site, hours: bad }));
    assert_eq!(code, RejectCode::SiteSetHoursBadHours);
}

#[test]
fn b72_b74_closing_frees_staff_shop_and_costs() {
    let mut g = tb();
    let (site, b) = post_shop(&mut g, F1);
    let who = accepted(hire(&mut g, F1, site, 0))
        .iter()
        .find_map(|e| match e.event {
            Event::StaffHired { citizen, .. } => Some(citizen),
            _ => None,
        })
        .unwrap();
    let (code, v) = rejected(send(&mut g, F2, Command::SiteClose { site }));
    assert_eq!((code, &v["args"]["why"]), (RejectCode::UnknownSite, &json!("not_your_site")));
    let (code, _) = rejected(send(&mut g, F1, Command::SiteClose { site: SiteId(9999) }));
    assert_eq!(code, RejectCode::UnknownSite);

    let events = accepted(send(&mut g, F1, Command::SiteClose { site }));
    assert!(events.iter().any(|e| matches!(e.event, Event::SiteClosed { .. })));
    assert_eq!(g.state().citizens.work[who.index()], u32::MAX);
    assert!(g.query("site.info", &json!({"site": site})).is_err());
    let before = cash(&g, F1);
    run_days(&mut g, 1);
    assert_eq!(cash(&g, F1), before);
    // the shop is for rent again
    rent(&mut g, F2, b, RentKind::Shop);
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b04_b05_others_see_roles_and_hours_only() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    accepted(hire(&mut g, F1, site, 0));
    let own = g.query("site.info", &json!({"site": site, "viewer": 0})).unwrap();
    let other = g.query("site.info", &json!({"site": site, "viewer": 1})).unwrap();
    assert_eq!(own["roles"], other["roles"]);
    assert_eq!(own["hours"], other["hours"]);
    assert!(!own["posts"].as_array().unwrap().is_empty());
    assert!(other["posts"].as_array().unwrap().is_empty());
    assert_eq!(other["store_capacity"], 0);
    assert!(g.query("site.info", &json!({"site": site, "viewer": 7})).is_err());
    assert!(g.query("site.info", &json!({"site": 99999})).is_err());
}

#[test]
fn b66_a_broken_staff_register_is_found() {
    let mut g = tb();
    tk::break_staff_register(&mut g);
    let found = g.check_invariants();
    assert!(found.iter().any(|v| v.rule == "staff.one_job_one_post"), "{found:?}");
}

#[test]
fn b11_roles_and_sites_survive_save_and_load() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    accepted(hire(&mut g, F1, site, 0));
    let k = kiosk(&g);
    rent(&mut g, F1, k, RentKind::Counter);
    let loaded = Game::load(&g.save(), content()).expect("load");
    assert_eq!(loaded.checksum(), g.checksum());
    assert_eq!(info(&loaded, site), info(&g, site));
    // roles follow the contents at once: without a counter, no acceptance
    tk::with_contents(&mut g, site, tk::post_shop(0, 40));
    assert_eq!(info(&g, site)["roles"], json!([]));
    assert!(info(&g, site)["posts"].as_array().unwrap().is_empty());
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b75_every_firm_rents_and_hires_by_the_same_rules() {
    let run = |firm: FirmId| {
        let mut g = tb();
        let k = kiosk(&g);
        let a = rent(&mut g, firm, k, RentKind::Counter);
        let (b, _) = post_shop(&mut g, firm);
        accepted(hire(&mut g, firm, b, 0));
        let mut v = (info(&g, a), info(&g, b));
        v.0["firm"] = json!(null);
        v.1["firm"] = json!(null);
        (v, cash(&g, firm))
    };
    assert_eq!(run(F1), run(F2));
    let _ = CityId(0);
}
