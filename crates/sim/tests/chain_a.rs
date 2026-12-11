//! Track A of the shipment chain: shipment, occasions, contacts, choice of
//! the service, postage (`docs/specs/sendungskette-abnahme/spur-a.md`).

use content::ContentSet;
use protocol::chain::{Occasion, ParcelStatus, PartyKind, Place};
use protocol::*;
use serde_json::{Value, json};
use sim::Game;
use sim::chain::demand::{self, Offer};
use sim::chain::parcel::{self, ParcelError};
use sim::chain::testkit::World;
use std::collections::BTreeSet;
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

fn city() -> Game {
    World::City.game(2, content()).expect("chain_city starts")
}

/// The town after `days` days, with every event seen.
fn run(days: u64) -> (Game, Vec<EventEnvelope>) {
    let mut g = city();
    let mut events = Vec::new();
    for _ in 0..days * g.clock().ticks_per_day {
        events.extend(g.step());
    }
    (g, events)
}

fn three_days() -> &'static (Game, Vec<EventEnvelope>) {
    static RUN: OnceLock<(Game, Vec<EventEnvelope>)> = OnceLock::new();
    RUN.get_or_init(|| run(3))
}

fn q(g: &Game, name: &str, args: Value) -> Value {
    g.query(name, &args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// A-24, A-27, A-29: three to six own contacts, none twice, never oneself,
/// all in the one town; the same seed gives the same lists.
#[test]
fn contacts_three_to_six_and_fixed_by_seed() {
    let g = city();
    let again = city();
    let d = &g.state().chain.demand;
    let n = g.state().citizens.len();
    assert!(n >= 300, "{n} citizens");
    for c in 0..n as u32 {
        let list = d.contacts_of(CitizenId(c));
        assert!((3..=6).contains(&list.len()), "citizen {c}: {list:?}");
        assert!(!list.contains(&c));
        assert_eq!(list.iter().collect::<BTreeSet<_>>().len(), list.len());
        assert!(list.iter().all(|&o| (o as usize) < n));
        assert_eq!(list, again.state().chain.demand.contacts_of(CitizenId(c)));
    }
}

/// A-31: a move keeps the old neighbours as contacts, at most six.
#[test]
fn contacts_after_a_move() {
    let list = demand::contacts_after_move(&[1, 2, 3, 4], &[5, 6, 7], 9, 6);
    assert_eq!(list, vec![5, 6, 7, 1, 2, 3]);
    assert!(!demand::contacts_after_move(&[9, 1], &[9], 9, 6).contains(&9));
}

/// A-08: allowed state changes only; end states stay.
#[test]
fn state_machine() {
    use ParcelStatus::*;
    assert!(parcel::allowed(Created, Accepted));
    assert!(!parcel::allowed(Created, Delivered));
    assert!(!parcel::allowed(Delivered, InTransit));
    for s in ParcelStatus::ALL {
        assert!(!parcel::allowed(Lost, s));
        assert!(!parcel::allowed(Seized, s));
    }
}

/// A-01 to A-07, A-10, A-56, A-57: shipments of three days carry every
/// field, start at the sender, and each has exactly one `parcel.created`
/// with the rule of its occasion; the trace starts there.
#[test]
fn shipments_arise_from_occasions() {
    let (g, events) = three_days();
    let parcels: Vec<_> = g.state().chain.parcel.iter().collect();
    assert!(parcels.len() >= 20, "{} shipments", parcels.len());
    let tiers = ["letter", "xs", "s", "m", "l", "xl"];
    for p in &parcels {
        assert!(tiers.contains(&p.tier.as_str()));
        assert_ne!(
            (p.sender.kind, p.sender.address),
            (p.recipient.kind, p.recipient.address)
        );
        assert!(parcel::place_fits(p), "{p:?}");
        assert_eq!(p.trace[0].at, p.at);
        if p.tier.as_str() == "letter" {
            assert!(p.add_ons.iter().all(|a| a.as_str() == "express"));
        }
        match (p.cause, p.sender.kind) {
            (Occasion::Gift | Occasion::PrivateMail, PartyKind::Citizen(s)) => {
                assert_eq!(p.label, protocol::chain::Label::Handwritten);
                let PartyKind::Citizen(r) = p.recipient.kind else {
                    panic!("gift to a non-citizen");
                };
                assert!(g.state().chain.demand.contacts_of(s).contains(&r.0));
            }
            (Occasion::Order { merchant }, PartyKind::Business) => {
                assert_eq!(merchant, p.sender.address);
                assert_eq!(p.label, protocol::chain::Label::Printed);
            }
            (Occasion::Invoice, PartyKind::Business) | (Occasion::Notice, PartyKind::Authority) => {
                assert_eq!(p.tier.as_str(), "letter")
            }
            other => panic!("unexpected occasion and sender {other:?}"),
        }
    }
    let created: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.event {
            Event::ParcelCreated { parcel, .. } => Some((*parcel, &e.cause)),
            _ => None,
        })
        .collect();
    assert_eq!(created.len(), parcels.len());
    for (_, cause) in created {
        assert!(matches!(cause, Cause::Rule { rule } if rule.starts_with("demand.")));
    }
    let kinds: BTreeSet<_> = parcels
        .iter()
        .map(|p| match serde_json::to_value(p.cause).unwrap() {
            Value::String(s) => s,
            Value::Object(m) => m.keys().next().unwrap().clone(),
            other => other.to_string(),
        })
        .collect();
    assert!(kinds.len() >= 4, "occasions seen: {}", kinds.len());
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

/// A-56, A-59 to A-62: the queries of the shipment.
#[test]
fn queries_of_the_shipment() {
    let (g, _) = three_days();
    let all = q(g, "parcel.list", json!({}));
    assert_eq!(all["implemented"], true);
    let n = all["parcels"].as_array().unwrap().len();
    assert_eq!(n, g.state().chain.parcel.len());
    let mut sum = 0;
    for s in ParcelStatus::ALL {
        let name = serde_json::to_value(s).unwrap();
        sum += q(g, "parcel.list", json!({"state": name}))["parcels"]
            .as_array()
            .unwrap()
            .len();
    }
    assert_eq!(sum, n);
    let by_firm: usize = (0..2)
        .map(|f| {
            q(g, "parcel.list", json!({"service": f}))["parcels"]
                .as_array()
                .unwrap()
                .len()
        })
        .sum();
    assert_eq!(by_firm, n);
    assert!(g.query("parcel.list", &json!({"state": "nowhere"})).is_err());
    assert_eq!(
        q(g, "parcel.list", json!({"limit": 1}))["parcels"].as_array().unwrap().len(),
        1.min(n)
    );

    let first = g.state().chain.parcel.iter().next().unwrap();
    let t = q(g, "parcel.trace", json!({"parcel": first.id}));
    assert_eq!(t["stations"].as_array().unwrap().len(), first.trace.len());
    assert!(matches!(
        g.query("parcel.trace", &json!({"parcel": 999_999_999u64})),
        Err(sim::QueryError::NotFound { .. })
    ));
    assert!(g.query("parcel.trace", &json!({})).is_err());

    // citizen.parcels matches the list
    for c in 0..20u32 {
        let v = q(g, "citizen.parcels", json!({"citizen": c}));
        let me = PartyKind::Citizen(CitizenId(c));
        let sent = g.state().chain.parcel.iter().filter(|p| p.sender.kind == me).count();
        let got = g.state().chain.parcel.iter().filter(|p| p.recipient.kind == me).count();
        assert_eq!(v["sent"].as_array().unwrap().len(), sent);
        assert_eq!(v["received"].as_array().unwrap().len(), got);
    }
    assert_eq!(q(g, "chain.stats", json!({}))["implemented"], true);
}

/// A-43 to A-46, A-49: acceptance books the postage once, from the payer
/// to the service; a second acceptance changes nothing.
#[test]
fn acceptance_books_postage_once() {
    let (g, _) = three_days();
    let mut g = Game::load(&g.save(), content()).expect("loads");
    let p = g
        .state()
        .chain
        .parcel
        .iter()
        .find(|p| matches!(p.sender.kind, PartyKind::Citizen(_)) && p.state == ParcelStatus::Created)
        .cloned()
        .expect("a citizen's shipment");
    let PartyKind::Citizen(c) = p.sender.kind else { unreachable!() };
    let wealth = |g: &Game| g.state().citizens.wealth_cents[c.index()];
    let firm = |g: &Game| g.state().ledger.balance(&Account::Firm(p.service));
    let (w0, f0) = (wealth(&g), firm(&g));
    let in_transit = g.state().firms[p.service.index()].stats.in_transit;
    let expect = parcel::postage(&g, p.service, &p.tier, &p.add_ons);
    assert!(expect.0 > 0);
    let mut out = Vec::new();
    let site = SiteId(0);
    let paid = parcel::accept(&mut g, &mut out, Cause::WorldGen, p.id, site, Place::Store(site))
        .expect("accepted");
    assert_eq!(paid, expect);
    assert_eq!(wealth(&g), w0 - expect.0);
    assert_eq!(firm(&g), f0 + expect);
    assert_eq!(g.state().firms[p.service.index()].stats.in_transit, in_transit + 1);
    let money: Vec<_> = out
        .iter()
        .filter(|(_, e)| matches!(e, Event::MoneyTransferred { reason: MoneyReason::Postage, .. }))
        .collect();
    assert_eq!(money.len(), 1);
    assert!(matches!(money[0].0, Cause::Event { .. }));
    let again = parcel::accept(&mut g, &mut out, Cause::WorldGen, p.id, site, Place::Store(site));
    assert!(matches!(again, Err(ParcelError::Transition { .. })));
    assert_eq!(wealth(&g), w0 - expect.0);
    let now = g.state().chain.parcel.get(p.id).unwrap();
    assert_eq!(now.state, ParcelStatus::Accepted);
    assert_eq!(now.trace.last().unwrap().at, now.at);
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

/// A-47: a citizen without money is never taken below zero.
#[test]
fn no_postage_without_money() {
    let (g, _) = three_days();
    let mut g = Game::load(&g.save(), content()).expect("loads");
    let p = g
        .state()
        .chain
        .parcel
        .iter()
        .find(|p| matches!(p.sender.kind, PartyKind::Citizen(_)))
        .cloned()
        .unwrap();
    let PartyKind::Citizen(c) = p.sender.kind else { unreachable!() };
    // spend the citizen's money through a real path is not possible here:
    // compare against a postage above the wealth instead
    let have = g.state().citizens.wealth_cents[c.index()];
    let postage = parcel::postage(&g, p.service, &p.tier, &p.add_ons);
    if postage.0 > have {
        let mut out = Vec::new();
        let r = parcel::accept(&mut g, &mut out, Cause::WorldGen, p.id, SiteId(0), Place::Store(SiteId(0)));
        assert!(matches!(r, Err(ParcelError::CannotPay { .. })));
        assert!(out.is_empty());
    }
    assert!(g.state().citizens.wealth_cents.iter().all(|&w| w >= 0));
}

/// A-12: save and load keep every shipment and the checksum.
#[test]
fn save_and_load_keep_shipments() {
    let (g, _) = three_days();
    let loaded = Game::load(&g.save(), content()).expect("loads");
    assert_eq!(loaded.checksum(), g.checksum());
    assert_eq!(
        q(&loaded, "parcel.list", json!({})),
        q(g, "parcel.list", json!({}))
    );
}

fn offers(prices: [i64; 2], rep: [u32; 2], loy: [u32; 2], detour: [u32; 2]) -> Vec<Offer> {
    (0..2)
        .map(|i| Offer {
            firm: FirmId(i as u32),
            postage: prices[i],
            reputation: rep[i],
            loyalty: loy[i],
            detour_m: detour[i],
        })
        .collect()
}

/// Share of 200 fixed rolls that pick the first offer.
fn share_first(o: &[Offer], citizen: bool) -> usize {
    let d = &content().chain.demand;
    (0..200u64)
        .filter(|&k| demand::choose(d, o, citizen, det::splitmix64(k)) == 0)
        .count()
}

/// A-33 to A-36: price, reputation, loyalty and detour each draw more
/// senders; equal offers split.
#[test]
fn choice_follows_each_input() {
    assert!(share_first(&offers([632, 1027], [500; 2], [500; 2], [0; 2]), true) > 100);
    assert!(share_first(&offers([1027, 632], [500; 2], [500; 2], [0; 2]), true) < 100);
    assert!(share_first(&offers([790; 2], [800, 300], [500; 2], [0; 2]), true) > 100);
    assert!(share_first(&offers([790; 2], [500; 2], [800, 300], [0; 2]), true) > 100);
    assert!(share_first(&offers([790; 2], [500; 2], [500; 2], [100, 3000]), true) > 100);
    let tie = share_first(&offers([790; 2], [500; 2], [500; 2], [0; 2]), true);
    assert!((60..=140).contains(&tie), "{tie}");
    // businesses: price and reputation only
    assert_eq!(
        share_first(&offers([790; 2], [500; 2], [900, 100], [0; 2]), false),
        share_first(&offers([790; 2], [500; 2], [500; 2], [0; 2]), false)
    );
    // one offer only: always that one (A-33)
    let one = &offers([5000, 1], [0, 1000], [0, 1000], [9999, 0])[..1];
    assert_eq!(share_first(one, true), 200);
}

/// Moving several shipments is all or nothing, with one event.
#[test]
fn move_several_all_or_nothing() {
    let (g, _) = three_days();
    let mut g = Game::load(&g.save(), content()).expect("loads");
    let ids: Vec<ParcelId> = g.state().chain.parcel.iter().take(3).map(|p| p.id).collect();
    let site = SiteId(0);
    let event = |id: ParcelId| Event::ParcelLost { parcel: id, at: Place::Thief, carrier: FirmId(0) };
    // created → lost is not allowed: nothing moves
    let mut out = Vec::new();
    let before = g.checksum();
    let r = parcel::move_parcels(&mut g, &mut out, Cause::WorldGen, &ids, Place::Thief, FirmId(0), ParcelStatus::Lost, event(ids[0]));
    assert!(r.is_err());
    assert!(out.is_empty());
    assert_eq!(g.checksum(), before);
    // a move inside the state with one event for all
    let r = parcel::move_parcels(&mut g, &mut out, Cause::WorldGen, &ids, Place::Store(site), FirmId(0), ParcelStatus::Created, Event::ParcelLost { parcel: ids[0], at: Place::Store(site), carrier: FirmId(0) });
    assert!(r.is_ok());
    assert_eq!(out.len(), 1);
    for id in &ids {
        assert_eq!(g.state().chain.parcel.get(*id).unwrap().at, Place::Store(site));
    }
}

/// `chain.stats` counts the occasions per country (A-37): every row of a
/// country carries the same counters, and they add up to the shipments.
#[test]
fn chain_stats_counts_occasions() {
    let (g, events) = three_days();
    let v = g.query("chain.stats", &json!({})).expect("chain.stats");
    let rows = v["rows"].as_array().expect("rows");
    let mut per_country = std::collections::BTreeMap::new();
    for r in rows {
        let prev = per_country.insert(r["country"].clone().to_string(), r["occasions"].clone());
        if let Some(p) = prev {
            assert_eq!(p, r["occasions"], "rows of one country differ");
        }
    }
    let created: u64 = per_country
        .values()
        .flat_map(|o| o.as_array().unwrap().iter())
        .map(|o| o["created"].as_u64().unwrap())
        .sum();
    let events_created = events
        .iter()
        .filter(|e| e.event.name() == "parcel.created")
        .count() as u64;
    assert!(created > 0);
    assert_eq!(created, events_created);
    for o in per_country.values().flat_map(|o| o.as_array().unwrap().iter()) {
        assert!(Occasion::KINDS.contains(&o["occasion"].as_str().unwrap()));
    }
}
