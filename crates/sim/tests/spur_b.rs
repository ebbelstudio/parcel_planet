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

fn hire(g: &mut Game, firm: FirmId, site: SiteId, count: u16) -> CommandOutcome {
    send(g, firm, Command::StaffHire { site, count })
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
    assert_eq!(v["store_capacity"], json!(sim::chain::site::rules(&g).kiosk_store_cells));
    assert_eq!(v["hours"], json!(sim::chain::site::rules(&g).operator_hours));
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
    let (code, _) = rejected(hire(&mut g, F1, site, 1));
    assert_eq!(code, RejectCode::StaffHireOperatorPost);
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
    assert_eq!(code, RejectCode::SiteRentTaken, "{v}");
    let home = of_type(&g, "home_house_poor")[0];
    let (code, _) = rejected(send(&mut g, F2, Command::SiteRent { building: home, kind: RentKind::Counter }));
    assert_eq!(code, RejectCode::SiteRentNotForRent);
    let (code, _) = rejected(send(&mut g, F2, Command::SiteRent { building: BuildingId(999_999), kind: RentKind::Counter }));
    assert_eq!(code, RejectCode::SiteRentUnknownBuilding);
    assert_eq!(g.checksum(), sum);
}

#[test]
fn b19_b20_b21_an_empty_shop_pays_rent_every_day() {
    let mut g = tb();
    let busy = shop(&g, 0);
    let (code, _) = rejected(send(&mut g, F1, Command::SiteRent { building: busy, kind: RentKind::Shop }));
    assert_eq!(code, RejectCode::SiteRentOccupied);

    tk::with_vacant_shop(&mut g, busy);
    let site = rent(&mut g, F1, busy, RentKind::Shop);
    let v = info(&g, site);
    assert_eq!(v["kind"], "rented_shop");
    assert_eq!(v["roles"], json!([]));
    let area = v["area_m2"].as_i64().unwrap();
    let day_rent = sim::chain::site::rules(&g).shop_rent_cents_per_m2_day * area;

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

    let events = accepted(hire(&mut g, F1, site, 1));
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

    // all or nothing: one post more than is free
    let free = info(&g, site)["posts"].as_array().unwrap().iter().filter(|p| p["citizen"].is_null()).count();
    let (code, _) = rejected(hire(&mut g, F1, site, free as u16 + 1));
    assert_eq!(code, RejectCode::StaffHirePostTaken);
    let (code, _) = rejected(hire(&mut g, F1, site, 0));
    assert_eq!(code, RejectCode::StaffHirePostTaken);
    let (code, _) = rejected(hire(&mut g, F2, site, 1));
    assert_eq!(code, RejectCode::StaffHireNotYourSite);

    let wealth = g.state().citizens.wealth_cents[who.index()];
    let events = run_days(&mut g, 1);
    let wage = sim::chain::site::rules(&g).counter_wage_cents_per_day;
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
    assert_eq!(code, RejectCode::SiteSetHoursOperatorHours, "{v}");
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
    let who = accepted(hire(&mut g, F1, site, 1))
        .iter()
        .find_map(|e| match e.event {
            Event::StaffHired { citizen, .. } => Some(citizen),
            _ => None,
        })
        .unwrap();
    let (code, v) = rejected(send(&mut g, F2, Command::SiteClose { site }));
    assert_eq!(code, RejectCode::SiteCloseNotYourSite, "{v}");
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
    accepted(hire(&mut g, F1, site, 1));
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
    accepted(hire(&mut g, F1, site, 1));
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
        accepted(hire(&mut g, firm, b, 1));
        let mut v = (info(&g, a), info(&g, b));
        v.0["firm"] = json!(null);
        v.1["firm"] = json!(null);
        (v, cash(&g, firm))
    };
    assert_eq!(run(F1), run(F2));
    let _ = CityId(0);
}

// ----- stage 2: counter, queue, store, mailbox, locker, pickups -----

use protocol::chain::{AcceptRefusal, ParcelStatus, Place};
use protocol::{CitizenId, ParcelId};
use sim::chain::counter::testkit as ck;
use sim::chain::counter::{Arrival, NoRoom, Why};

/// Citizens with money for postage, by id.
fn payers(g: &Game, n: usize) -> Vec<CitizenId> {
    let w = &g.state().citizens.wealth_cents;
    (0..w.len() as u32)
        .filter(|&i| w[i as usize] >= 100_000)
        .filter(|&i| !g.state().chain.staff.jobs.contains_key(&CitizenId(i)))
        .map(CitizenId)
        .take(n)
        .collect()
}

/// Step until `f` holds, at most two days.
fn until(g: &mut Game, f: impl Fn(&Game) -> bool) -> Vec<EventEnvelope> {
    let mut events = Vec::new();
    for _ in 0..2 * g.clock().ticks_per_day {
        if f(g) {
            return events;
        }
        events.extend(g.step());
    }
    panic!("condition not reached in two days");
}

fn staffed(g: &Game, site: SiteId) -> bool {
    info(g, site)["staffed_now"].as_u64().unwrap() > 0
}

/// A2 with one counter, staffed and open now.
fn open_counter(g: &mut Game, cells: u32) -> SiteId {
    let (site, _) = post_shop(g, F1);
    tk::with_contents(g, site, tk::post_shop(1, cells));
    accepted(hire(g, F1, site, 1));
    until(g, |g| staffed(g, site));
    site
}

fn accepted_parcels(events: &[EventEnvelope]) -> Vec<ParcelId> {
    events
        .iter()
        .filter_map(|e| match e.event {
            Event::ParcelAccepted { parcel, .. } => Some(parcel),
            _ => None,
        })
        .collect()
}

fn state(g: &Game, p: ParcelId) -> ParcelStatus {
    g.state().chain.parcel.get(p).unwrap().state
}

fn turned_away(g: &Game, c: CitizenId) -> Option<Why> {
    g.state().chain.counter.turned_away.iter().rev().find(|t| t.citizen == c).map(|t| t.why)
}

#[test]
fn b27_b29_b31_b33_the_counter_serves_in_order_of_arrival() {
    let mut g = tb();
    let site = open_counter(&mut g, 40);
    let c = payers(&g, 3);
    let p0 = ck::parcel(&mut g, c[0], F1, "s", &[]);
    let p1 = ck::parcel(&mut g, c[1], F1, "m", &[]);
    let p2 = ck::parcel(&mut g, c[1], F1, "xs", &[]);
    let p3 = ck::parcel(&mut g, c[2], F1, "letter", &[]);
    for (who, ps) in [(c[0], vec![p0]), (c[1], vec![p1, p2]), (c[2], vec![p3])] {
        assert_eq!(ck::arrive(&mut g, who, site, &ps), Arrival::Queued);
    }
    // one visit each; the second arrival does not queue again
    assert_eq!(ck::arrive(&mut g, c[0], site, &[p0]), Arrival::Nothing);
    g.step();
    assert_eq!(info(&g, site)["queue"], json!([c[1], c[2]]));
    assert_eq!(info(&g, site)["serving"], json!([c[0]]));
    let events = until(&mut g, |g| state(g, p3) == ParcelStatus::Accepted);
    assert_eq!(accepted_parcels(&events), vec![p0, p1, p2, p3]);
    assert_eq!(info(&g, site)["backlog"], 0);
    for p in [p0, p1, p2, p3] {
        assert_eq!(g.state().chain.parcel.get(p).unwrap().at, Place::Store(site));
    }
    // S 1 + M 2 + XS 1 + one cell of letters
    assert_eq!(info(&g, site)["store_used"], 5);
    let postage = events
        .iter()
        .filter(|e| matches!(e.event, Event::MoneyTransferred { reason: MoneyReason::Postage, .. }))
        .count();
    assert_eq!(postage, 4);
    // no commission at an own counter
    assert!(!events.iter().any(|e| matches!(e.event, Event::MoneyTransferred { reason: MoneyReason::Commission, .. })));
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b28_service_time_is_tier_plus_add_ons() {
    let mut g = tb();
    let c = payers(&g, 1)[0];
    let plain = ck::parcel(&mut g, c, F1, "m", &[]);
    let fragile = ck::parcel(&mut g, c, F1, "m", &["fragile"]);
    let r = sim::chain::site::rules(&g);
    let secs = |t: &str| r.service_seconds_by_tier.iter().find(|x| x.tier.as_str() == t).unwrap().seconds as u64;
    let add = r.service_seconds_by_add_on.iter().find(|x| x.add_on.as_str() == "fragile").unwrap().seconds as u64;
    let spt = 10;
    assert_eq!(sim::chain::counter::service_ticks(&g, &[plain]), secs("m").div_ceil(spt));
    assert_eq!(sim::chain::counter::service_ticks(&g, &[plain, fragile]), (2 * secs("m") + add).div_ceil(spt));
}

#[test]
fn b12_b13_a_kiosk_counter_earns_the_operator_a_commission() {
    let mut g = tb();
    let k = kiosk(&g);
    let site = rent(&mut g, F1, k, RentKind::Counter);
    tk::with_contents(&mut g, site, tk::post_shop(1, 40));
    until(&mut g, |g| staffed(g, site));
    let c = payers(&g, 1)[0];
    let p = ck::parcel(&mut g, c, F1, "s", &[]);
    assert_eq!(ck::arrive(&mut g, c, site, &[p]), Arrival::Queued);
    let events = until(&mut g, |g| state(g, p) == ParcelStatus::Accepted);
    let fee = events
        .iter()
        .find_map(|e| match &e.event {
            Event::MoneyTransferred { reason: MoneyReason::Commission, amount, from, .. } => Some((from.clone(), amount.0)),
            _ => None,
        })
        .expect("commission");
    assert_eq!(fee, (Account::Firm(F1), sim::chain::site::rules(&g).counter_commission_cents));
}

#[test]
fn b35_without_money_nothing_is_accepted() {
    let mut g = tb();
    let site = open_counter(&mut g, 40);
    let c = payers(&g, 1)[0];
    let p = ck::parcel(&mut g, c, F1, "xl", &[]);
    ck::with_wealth(&mut g, c, 0);
    ck::arrive(&mut g, c, site, &[p]);
    until(&mut g, |g| turned_away(g, c).is_some());
    assert_eq!(turned_away(&g, c), Some(Why::CannotPay));
    assert_eq!(state(&g, p), ParcelStatus::Created);
    assert_eq!(g.state().citizens.wealth_cents[c.index()], 0);
}

#[test]
fn b39_b40_a_full_store_refuses_per_shipment() {
    let mut g = tb();
    let site = open_counter(&mut g, 1);
    let c = payers(&g, 1)[0];
    let m = ck::parcel(&mut g, c, F1, "m", &[]);
    let letter = ck::parcel(&mut g, c, F1, "letter", &[]);
    ck::arrive(&mut g, c, site, &[m, letter]);
    let events = until(&mut g, |g| turned_away(g, c).is_some());
    assert_eq!(turned_away(&g, c), Some(Why::Refused(AcceptRefusal::StoreFull)));
    assert_eq!(state(&g, m), ParcelStatus::Created);
    assert_eq!(state(&g, letter), ParcelStatus::Accepted);
    assert!(events.iter().any(|e| matches!(e.event, Event::ParcelAcceptRejected { reason: AcceptRefusal::StoreFull, parcel, .. } if parcel == m)));
}

#[test]
fn b45_b68_nobody_at_the_counter_means_closed() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    let c = payers(&g, 1)[0];
    let p = ck::parcel(&mut g, c, F1, "s", &[]);
    // nobody hired: closed even in opening hours
    assert_eq!(ck::arrive(&mut g, c, site, &[p]), Arrival::Away(Why::Closed));
    assert_eq!(state(&g, p), ParcelStatus::Created);
}

#[test]
fn b32_who_waits_too_long_leaves() {
    let mut g = tb();
    let site = open_counter(&mut g, 400);
    let c = payers(&g, 40);
    for &who in &c {
        let p = ck::parcel(&mut g, who, F1, "xl", &["valuable"]);
        ck::arrive(&mut g, who, site, &[p]);
    }
    let patience = g.clock().minutes_to_ticks(u64::from(sim::chain::site::rules(&g).queue_patience_minutes));
    for _ in 0..=patience + 1 {
        g.step();
    }
    let left = g.state().chain.counter.turned_away.iter().filter(|t| t.why == Why::Patience).count();
    assert!(left > 0, "nobody left the queue");
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b48_b49_b60_mailbox_takes_letters_only_at_any_hour() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    tk::with_contents(&mut g, site, sim::chain::site::Contents { mailboxes: 1, ..Default::default() });
    let c = payers(&g, 1)[0];
    let letter = ck::parcel(&mut g, c, F1, "letter", &[]);
    let (r, events) = ck::drop_in(&mut g, c, site, letter);
    assert_eq!(r, Ok(()));
    assert!(events.iter().any(|e| matches!(e, Event::ParcelAccepted { .. })));
    assert_eq!(g.state().chain.parcel.get(letter).unwrap().at, sim::chain::counter::mailbox_place(site));
    let parcel = ck::parcel(&mut g, c, F1, "s", &[]);
    assert_eq!(ck::drop_in(&mut g, c, site, parcel).0, Err(Why::Refused(AcceptRefusal::LettersOnly)));
    let valuable = ck::parcel(&mut g, c, F1, "letter", &["valuable"]);
    assert_eq!(ck::drop_in(&mut g, c, site, valuable).0, Err(Why::CounterOnly));
    // F2's letter does not go into F1's mailbox
    let other = ck::parcel(&mut g, c, F2, "letter", &[]);
    assert!(ck::drop_in(&mut g, c, site, other).0.is_err());
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b50_a_full_mailbox_refuses() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    tk::with_contents(&mut g, site, sim::chain::site::Contents { mailboxes: 1, ..Default::default() });
    let c = payers(&g, 1)[0];
    let room = sim::chain::site::rules(&g).mailbox_letters;
    for _ in 0..room {
        let l = ck::parcel(&mut g, c, F1, "letter", &[]);
        ck::with_wealth(&mut g, c, 1_000_000);
        assert_eq!(ck::drop_in(&mut g, c, site, l).0, Ok(()));
    }
    let l = ck::parcel(&mut g, c, F1, "letter", &[]);
    assert_eq!(ck::drop_in(&mut g, c, site, l).0, Err(Why::Refused(AcceptRefusal::MailboxFull)));
}

#[test]
fn b55_b57_the_locker_takes_the_smallest_fitting_compartment() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    tk::with_contents(&mut g, site, sim::chain::site::Contents { lockers: 1, ..Default::default() });
    let c = payers(&g, 1)[0];
    let r = sim::chain::site::rules(&g);
    let count = |t: &str| r.locker_compartments.iter().find(|x| x.tier.as_str() == t).unwrap().count;
    // all M, then all L, then XL compartments take M parcels
    let fit = count("m") + count("l") + count("xl");
    for _ in 0..fit {
        let p = ck::parcel(&mut g, c, F1, "m", &[]);
        ck::with_wealth(&mut g, c, 1_000_000);
        assert_eq!(ck::drop_in(&mut g, c, site, p).0, Ok(()));
    }
    let p = ck::parcel(&mut g, c, F1, "m", &[]);
    assert_eq!(ck::drop_in(&mut g, c, site, p).0, Err(Why::Refused(AcceptRefusal::LockerFull)));
    // a smaller one still fits
    let xs = ck::parcel(&mut g, c, F1, "xs", &[]);
    assert_eq!(ck::drop_in(&mut g, c, site, xs).0, Ok(()));
    assert_eq!(info(&g, site)["locker"], fit + 1);
}

#[test]
fn b58_b59_pickups_wait_in_the_locker_and_go_back_after_days() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    tk::with_contents(&mut g, site, sim::chain::site::Contents { lockers: 1, ..Default::default() });
    let c = payers(&g, 3);
    let p = ck::parcel_to(&mut g, c[2], c[0], F1, "s", &[]);
    ck::out_for_delivery(&mut g, p, c[1]);
    assert!(matches!(ck::put_for_pickup(&mut g, p, site, c[0]), Ok(Place::Part { .. })));
    assert_eq!(info(&g, site)["pickups"], 1);
    assert_eq!(ck::collect(&mut g, c[1], site), vec![]);
    assert_eq!(ck::collect(&mut g, c[0], site), vec![p]);
    assert_eq!(state(&g, p), ParcelStatus::Delivered);
    assert_eq!(info(&g, site)["locker"], 0);

    // not picked up: back after the pickup days
    let q = ck::parcel_to(&mut g, c[2], c[0], F1, "s", &[]);
    ck::out_for_delivery(&mut g, q, c[1]);
    ck::put_for_pickup(&mut g, q, site, c[0]).unwrap();
    let events = ck::expire_pickups_now(&mut g);
    assert!(events.iter().any(|e| matches!(e, Event::ParcelReturned { parcel, .. } if *parcel == q)));
    assert_eq!(state(&g, q), ParcelStatus::Returned);
    assert_eq!(info(&g, site)["pickups"], 0);
    // a tour takes it back out
    assert_eq!(ck::take(&mut g, site, &[q, q], c[1]), vec![q]);
    assert_eq!(info(&g, site)["locker"], 0);
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn b61_b62_valuables_wait_at_the_counter() {
    let mut g = tb();
    let site = open_counter(&mut g, 40);
    tk::with_contents(&mut g, site, sim::chain::site::Contents { lockers: 1, ..tk::post_shop(1, 40) });
    let c = payers(&g, 3);
    let p = ck::parcel_to(&mut g, c[2], c[0], F1, "s", &["valuable"]);
    ck::out_for_delivery(&mut g, p, c[1]);
    assert_eq!(ck::put_for_pickup(&mut g, p, site, c[0]), Ok(Place::Store(site)));
    until(&mut g, |g| staffed(g, site));
    assert_eq!(ck::arrive(&mut g, c[0], site, &[]), Arrival::Queued);
    let events = until(&mut g, |g| state(g, p) == ParcelStatus::Delivered);
    // no postage and no commission for a pickup
    assert!(!events.iter().any(|e| matches!(e.event, Event::MoneyTransferred { reason: MoneyReason::Postage | MoneyReason::Commission, .. })));
    assert_eq!(info(&g, site)["store_used"], 0);
}

#[test]
fn b63_no_room_leaves_the_shipment_with_the_carrier() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    tk::with_contents(&mut g, site, tk::post_shop(1, 0));
    let c = payers(&g, 2);
    let p = ck::parcel(&mut g, c[0], F1, "s", &[]);
    ck::out_for_delivery(&mut g, p, c[1]);
    assert_eq!(ck::put_for_pickup(&mut g, p, site, c[0]), Err(NoRoom::Full));
    assert_eq!(g.state().chain.parcel.get(p).unwrap().at, Place::Citizen(c[1]));
}

#[test]
fn b42_b43_take_never_more_than_is_there_and_the_store_is_checked() {
    let mut g = tb();
    let site = open_counter(&mut g, 40);
    let c = payers(&g, 2);
    let p = ck::parcel(&mut g, c[0], F1, "s", &[]);
    ck::arrive(&mut g, c[0], site, &[p]);
    until(&mut g, |g| state(g, p) == ParcelStatus::Accepted);
    let stranger = ck::parcel(&mut g, c[0], F1, "s", &[]);
    assert_eq!(ck::take(&mut g, site, &[p, p, stranger], c[1]), vec![p]);
    assert_eq!(info(&g, site)["store_used"], 0);
    assert!(g.check_invariants().is_empty());
    // back from the tour into the store
    assert_eq!(ck::put_back(&mut g, p, site), Ok(()));
    assert_eq!(sim::chain::counter::store(&g, site), &[p]);
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
    assert_eq!(ck::take(&mut g, site, &[p], c[1]), vec![p]);
    ck::break_store(&mut g, site, stranger);
    assert!(g.check_invariants().iter().any(|v| v.code == "E-SIM-0012"));
}

#[test]
fn b87_an_accepted_shipment_is_not_taken_twice() {
    let mut g = tb();
    let site = open_counter(&mut g, 40);
    let c = payers(&g, 1)[0];
    let p = ck::parcel(&mut g, c, F1, "s", &[]);
    ck::arrive(&mut g, c, site, &[p]);
    until(&mut g, |g| state(g, p) == ParcelStatus::Accepted);
    assert_eq!(ck::arrive(&mut g, c, site, &[p]), Arrival::Nothing);
}

#[test]
fn c18_delivery_vehicles_give_driver_posts() {
    let mut g = tb();
    let (site, _) = post_shop(&mut g, F1);
    let n = |g: &Game| info(g, site)["posts"].as_array().unwrap().len();
    let counters = n(&g);
    tk::with_vehicles(&mut g, site, 2);
    assert_eq!(n(&g), 3 * counters);
    use sim::chain::staff::{DRIVER_POSTS, PostKind, post_kind};
    assert_eq!(post_kind(PostId(0)), PostKind::Counter);
    assert_eq!(post_kind(PostId(DRIVER_POSTS)), PostKind::Driver);
    // the counter posts fill first, then the driver posts
    let events = accepted(hire(&mut g, F1, site, counters as u16 + 1));
    let hired: Vec<(PostId, CitizenId)> = events
        .iter()
        .filter_map(|e| match e.event {
            Event::StaffHired { post, citizen, .. } => Some((post, citizen)),
            _ => None,
        })
        .collect();
    assert_eq!(hired.len(), counters + 1);
    let (post, driver) = *hired.last().unwrap();
    assert_eq!(post, PostId(DRIVER_POSTS));
    // fewer counters leave the driver where he is
    tk::with_contents(&mut g, site, tk::post_shop(0, 40));
    assert_eq!(g.state().chain.staff.jobs.get(&driver), Some(&(site, post)));
    until(&mut g, |g| !sim::chain::staff::drivers_on_shift(g, site, g.tick()).is_empty());
    assert_eq!(sim::chain::staff::drivers_on_shift(&g, site, g.tick()), vec![driver]);
    let end = sim::chain::staff::shift_end(&g, site, driver, g.tick()).unwrap();
    assert!(end > g.tick());
    // a driver does not staff a counter
    assert_eq!(info(&g, site)["staffed_now"], 0);
}

// ----- load (B-88, B-89): stage Lang, run by hand in release -----

/// Mean and longest tick in microseconds over `ticks` ticks; `work` runs
/// before each tick and counts as part of it (the arrivals of the hook).
fn tick_times(g: &mut Game, ticks: u64, mut work: impl FnMut(&mut Game, u64)) -> (f64, f64) {
    let mut all = Vec::with_capacity(ticks as usize);
    for t in 0..ticks {
        let start = std::time::Instant::now();
        work(g, t);
        g.step();
        all.push(start.elapsed().as_secs_f64() * 1e6);
    }
    let mean = all.iter().sum::<f64>() / ticks as f64;
    all.sort_by(f64::total_cmp);
    let top: f64 = all.iter().rev().take(10).sum();
    println!(
        "  median {:.1} us, p99 {:.1} us, ten longest {:.0} us together",
        all[all.len() / 2],
        all[all.len() * 99 / 100],
        top
    );
    (mean, *all.last().unwrap())
}

/// `cargo nextest run --release -p sim --features testkit --run-ignored only -E 'test(b88)' --no-capture`
#[test]
#[ignore = "load test, stage Lang"]
fn b88_b89_load_of_sites_mailboxes_and_hand_ins() {
    use sim::chain::site::Contents;
    let days = 5;
    let ticks = days * tb().clock().ticks_per_day;
    let empty = Contents { counters: 1, customer_door: true, store_cells: 40, mailboxes: 2, ..Default::default() };
    let run = |sites: u32, hand_ins_per_day: u64| {
        let mut g = tb();
        let ids = tk::with_many_sites(&mut g, F1, sites, empty.clone());
        let save_before = g.save().len();
        let per_day = g.clock().ticks_per_day;
        let citizens = g.state().citizens.work.len() as u32;
        let mut n = 0u64;
        let (mean, max) = tick_times(&mut g, ticks, |g, t| {
            // spread the hand-ins evenly over the ticks of a day
            let due = (t + 1) * hand_ins_per_day / per_day - t * hand_ins_per_day / per_day;
            for _ in 0..due {
                let c = CitizenId((n % u64::from(citizens)) as u32);
                let site = ids[(n % ids.len() as u64) as usize];
                ck::with_wealth(g, c, 1_000_000);
                let p = ck::parcel(g, c, F1, "letter", &[]);
                let _ = ck::drop_in(g, c, site, p);
                n += 1;
            }
        });
        (mean, max, save_before, g)
    };
    let (base_mean, base_max, base_save, _) = run(0, 0);
    let (e500_mean, e500_max, e500_save, _) = run(500, 0);
    let (e5000_mean, e5000_max, e5000_save, _) = run(5000, 0);
    let (busy_mean, busy_max, _, busy) = run(500, 20_000);
    let in_boxes: usize = busy.state().chain.counter.mailboxes.values().map(Vec::len).sum();
    let per_site = (e5000_save - base_save) as f64 / 5000.0;
    println!("ticks {ticks} (days {days}), TB world");
    println!("no sites:            mean {base_mean:.1} us, max {base_max:.0} us");
    println!("500 empty sites:     mean {e500_mean:.1} us, max {e500_max:.0} us");
    println!("5000 empty sites:    mean {e5000_mean:.1} us, max {e5000_max:.0} us");
    println!("500 sites, 20000/d:  mean {busy_mean:.1} us, max {busy_max:.0} us, in mailboxes {in_boxes}");
    println!("save size per empty site: {per_site:.0} bytes ({} with 500)", e500_save - base_save);
    println!("Site in memory: {} bytes plus map entry", std::mem::size_of::<sim::chain::site::Site>());
    assert_eq!(in_boxes, 100_000);
    let counts = busy.query("perf.counts", &json!({})).unwrap();
    assert_eq!(counts["chain_sites"]["in_mailboxes"], 100_000, "{counts}");
    assert_eq!(counts["chain_sites"]["sites"], 500);
    assert!(busy.check_invariants().is_empty(), "{:?}", busy.check_invariants());
}
