//! Running tours in the test town `chain_city` (C-01 to C-11, C-15, C-19,
//! C-21, C-41 to C-55, C-69 to C-76).

use super::*;
use crate::chain::parcel::NewParcel;
use crate::chain::site::Contents;
use crate::chain::testkit::World;
use crate::chain::{demand, delivery};
use protocol::chain::{Label, Occasion, Party, RentKind, Shift};
use protocol::{
    COMMAND_VERSION, Command, CommandEnvelope, CommandOutcome, EventEnvelope, PostId, RejectCode,
};

const FIRM: FirmId = FirmId(0);

fn send(g: &mut Game, firm: FirmId, command: Command) -> Result<Vec<EventEnvelope>, Reject> {
    let env = CommandEnvelope {
        version: COMMAND_VERSION,
        tick: g.tick(),
        firm,
        seq: 0,
        command,
    };
    match g.apply(&env) {
        CommandOutcome::Accepted { events } => Ok(events),
        CommandOutcome::Rejected { reject } => Err(reject),
    }
}

/// A town with a delivery branch of firm 0: a rented shop with one
/// counter, a loading point, one van and (if `driver`) one hired post
/// from 05:00 to 13:00.
struct Town {
    g: Game,
    site: SiteId,
}

fn town(driver: bool) -> Town {
    let mut g = World::City.game(2, test_content()).expect("game");
    let shop = (0..g.state.buildings.len())
        .find(|&i| g.state.buildings[i].kind == content::BuildingKind::Shop)
        .map(|i| BuildingId(i as u32))
        .expect("a shop");
    site::testkit::with_vacant_shop(&mut g, shop);
    let events = send(&mut g, FIRM, Command::SiteRent { building: shop, kind: RentKind::Shop }).expect("rent");
    let site = events
        .iter()
        .find_map(|e| match e.event {
            Event::SiteRented { site, .. } => Some(site),
            _ => None,
        })
        .expect("site.rented");
    site::testkit::with_contents(
        &mut g,
        site,
        Contents {
            counters: 1,
            customer_door: true,
            store_cells: 2000,
            loading: true,
            delivery_vehicles: 1,
            ..Contents::default()
        },
    );
    let hours = vec![Shift {
        start_minute: 300,
        minutes: 960,
        weekdays: 0x7f,
    }];
    send(&mut g, FIRM, Command::SiteSetHours { site, hours: hours.clone() }).expect("hours");
    send(
        &mut g,
        FIRM,
        Command::VehicleBuy {
            model: protocol::VehicleModelId::new("postvan_a").expect("id"),
        },
    )
    .expect("van");
    g.step(); // the van gets its home site and the site its driver posts
    if driver {
        let post = (0..8)
            .map(PostId)
            .find(|p| crate::chain::staff::post_kind(&g, site, *p) == crate::chain::staff::PostKind::Driver)
            .expect("a driver post");
        send(
            &mut g,
            FIRM,
            Command::StaffHire {
                site,
                post,
                shift: hours[0],
            },
        )
        .expect("hire");
    }
    Town { g, site }
}

impl Town {
    fn city(&self) -> protocol::CityId {
        site::city_of(&self.g, self.site).expect("city")
    }

    /// Citizens of the town with their own homes, in id order, skipping
    /// the staff.
    fn residents(&self, n: usize) -> Vec<CitizenId> {
        let city = self.city();
        let c = &self.g.state.citizens;
        let mut homes = BTreeSet::new();
        (0..c.len() as u32)
            .map(CitizenId)
            .filter(|id| c.city[id.index()] == city.0 && c.work[id.index()] == crate::citizens::NO_BUILDING)
            .filter(|id| homes.insert(c.home[id.index()]))
            .take(n)
            .collect()
    }

    fn party(&self, c: CitizenId) -> Party {
        let address = BuildingId(self.g.state.citizens.home[c.index()]);
        Party {
            kind: PartyKind::Citizen(c),
            address,
            post_code: demand::post_code(&self.g, address),
        }
    }

    /// A shipment from `from` to `to`, accepted into the branch's store.
    fn parcel(&mut self, from: CitizenId, to: CitizenId, tier: &str, valuable: bool) -> ParcelId {
        let mut out = Out::new();
        let cause = Cause::Rule { rule: "test".into() };
        let add_ons = if valuable {
            vec![self.g.content.chain.delivery.valuable_add_on.clone()]
        } else {
            Vec::new()
        };
        let n = NewParcel {
            tier: protocol::ids::ParcelTierId::new(tier).expect("tier"),
            add_ons,
            sender: self.party(from),
            recipient: self.party(to),
            cause: Occasion::Gift,
            label: Label::Printed,
            service: FIRM,
            at: Place::Citizen(from),
        };
        let id = parcel::create(&mut self.g, &mut out, cause.clone(), n);
        parcel::book(
            &mut self.g,
            &mut out,
            cause.clone(),
            protocol::Account::Mint,
            protocol::Account::Citizen(from),
            protocol::Cents(1_000_000),
            protocol::MoneyReason::Postage,
        );
        parcel::accept(&mut self.g, &mut out, cause.clone(), id, self.site, Place::Citizen(from)).expect("accepted");
        let event = Event::ParcelReturned { parcel: id, at: Place::Store(self.site), carrier: FIRM };
        crate::chain::counter::put_back(&mut self.g, &mut out, cause, id, self.site, event).expect("into the store");
        id
    }

    /// Keep a citizen away from home (or at home) until further notice.
    fn away(&mut self, c: CitizenId, away: bool) {
        let cz = &mut self.g.state.citizens;
        let i = c.index();
        if away {
            cz.state[i] = CitizenState::AtShop as u8;
            cz.location[i] = cz.home[i].wrapping_add(1);
        } else {
            cz.state[i] = CitizenState::AtHome as u8;
            cz.location[i] = cz.home[i];
        }
        cz.next_tick[i] = self.g.state.tick.0 + 10 * self.g.rules.clock.ticks_per_day;
    }

    /// Step until `done` or a day and a half went by.
    fn run_until(&mut self, mut done: impl FnMut(&Game) -> bool) -> Vec<EventEnvelope> {
        let mut events = Vec::new();
        let limit = self.g.rules.clock.ticks_per_day * 3 / 2;
        for _ in 0..limit {
            if done(&self.g) {
                return events;
            }
            events.extend(self.g.step());
        }
        panic!("not reached within {limit} ticks");
    }

    fn tour(&self) -> &Tour {
        self.g.state.chain.tour.iter().next().expect("a tour")
    }

    fn info(&self) -> Value {
        self.g
            .query("tour.info", &json!({"tour": self.tour().id}))
            .expect("tour.info")
    }
}

fn names(events: &[EventEnvelope], name: &str) -> usize {
    events.iter().filter(|e| e.event.name() == name).count()
}

/// C-01, C-04, C-18, C-41 to C-43, C-52, C-53, C-70, C-76, C-80: the
/// morning tour takes every shipment of the store, one stop per address,
/// delivers, drops, and comes back; nothing appears or vanishes.
#[test]
fn delivery_tour_runs_to_the_end() {
    let mut t = town(true);
    let r = t.residents(4);
    let (home_a, away_b, sender) = (r[0], r[1], r[2]);
    t.away(away_b, true);
    t.away(home_a, false);
    let letter = t.parcel(sender, home_a, "letter", false);
    let p1 = t.parcel(sender, home_a, "xs", false);
    let p2 = t.parcel(sender, home_a, "s", false);
    let dropped = t.parcel(sender, away_b, "m", false);
    let all = [letter, p1, p2, dropped];
    let delivered_before = t.g.state.firms[0].stats.delivered_total;
    let events = t.run_until(|g| g.state.chain.tour.iter().next().is_some());
    assert_eq!(names(&events, "tour.started"), 1, "C-01: one tour");
    let tour = t.tour().clone();
    assert_eq!(tour.stops.len(), 2, "C-04: one stop per address");
    assert_eq!(tour.stops[usize::from(tour.stops.iter().position(|s| s.parcels.contains(&p1)).unwrap() as u16)].parcels.len(), 3);
    assert_eq!(tour.driver, *t.g.state.chain.staff.posts.values().next().unwrap(), "C-18");
    for p in all {
        let p = t.g.state.chain.parcel.get(p).unwrap();
        assert_eq!((p.at, p.state), (Place::Vehicle(tour.vehicle), ParcelStatus::OutForDelivery), "C-53");
    }
    let id = tour.id;
    let events = t.run_until(|g| g.state.chain.tour.get(id).is_some_and(|t| t.ended.is_some()));
    assert_eq!(names(&events, "tour.stop_done"), 2, "C-52: one per stop");
    assert_eq!(names(&events, "tour.ended"), 1);
    let at = |p| t.g.state.chain.parcel.get(p).map(|p| (p.at, p.state)).unwrap();
    let home = |c: CitizenId| BuildingId(t.g.state.citizens.home[c.index()]);
    assert_eq!(at(letter), (Place::HouseMailbox(home(home_a)), ParcelStatus::Delivered), "C-41");
    assert_eq!(at(p1), (Place::Citizen(home_a), ParcelStatus::Delivered), "C-42");
    assert_eq!(at(dropped), (Place::Doorstep(home(away_b)), ParcelStatus::OutForDelivery), "C-43");
    assert_eq!(names(&events, "parcel.dropped"), 1);
    assert!(names(&events, "loyalty.changed") >= 6, "C-70: recipient and sender per delivery");
    assert_eq!(t.g.state.firms[0].stats.delivered_total, delivered_before + 3, "C-76");
    let counts: u32 = t.tour().stops.iter().map(|s| s.counts.total()).sum();
    assert_eq!(counts as usize + t.tour().left_behind.len(), all.len(), "C-52: sum");
    assert!(t.g.check_invariants().is_empty(), "{:?}", t.g.check_invariants());
}

/// C-05: the same state gives the same tour, byte for byte.
#[test]
fn same_state_same_tour() {
    let build = || {
        let mut t = town(true);
        let r = t.residents(6);
        for (i, c) in r.iter().enumerate().skip(1) {
            t.parcel(r[0], *c, ["xs", "s", "m", "letter", "l"][i % 5], false);
        }
        t.run_until(|g| g.state.chain.tour.iter().next().is_some());
        t.info().to_string()
    };
    assert_eq!(build(), build());
}

/// C-06, C-19: no shipments or no driver: no tour, the shipments stay.
#[test]
fn no_tour_without_shipments_or_driver() {
    let mut empty = town(true);
    let cutoff = empty.g.state.chain.tour.cutoffs.first().copied();
    let day = empty.g.rules.clock.ticks_per_day;
    for _ in 0..day {
        empty.g.step();
    }
    assert!(empty.g.state.chain.tour.iter().next().is_none(), "C-06 ({cutoff:?})");
    let mut nobody = town(false);
    let r = nobody.residents(2);
    let p = nobody.parcel(r[0], r[1], "s", false);
    for _ in 0..day {
        nobody.g.step();
    }
    assert!(nobody.g.state.chain.tour.iter().next().is_none(), "C-19");
    assert_eq!(nobody.g.state.chain.parcel.get(p).unwrap().at, Place::Store(nobody.site));
}

/// C-55, C-69: a dropped parcel goes in with its recipient; one soaked by
/// rain on the way in gets the damage refund.
#[test]
fn doorstep_parcel_is_taken_in_and_soaked_one_refunded() {
    let mut t = town(true);
    let r = t.residents(3);
    t.away(r[0], true);
    t.away(r[1], true);
    let dry = t.parcel(r[2], r[0], "s", false);
    let wet = t.parcel(r[2], r[1], "s", false);
    t.run_until(|g| g.state.chain.delivery.doorstep.len() == 2);
    // rain soaks the second one at the next tick
    let now = t.g.state.tick;
    t.g.state.chain.delivery.doorstep.get_mut(&wet).unwrap().rain_at = Some(Tick(now.0 + 1));
    t.g.state.chain.delivery.wake.insert((Tick(now.0 + 1), wet));
    t.away(r[0], false);
    t.away(r[1], false);
    for c in [r[0], r[1]] {
        t.g.state.citizens.next_tick[c.index()] = now.0 + 2;
    }
    let events = t.run_until(|g| g.state.chain.delivery.doorstep.is_empty());
    for (p, c) in [(dry, r[0]), (wet, r[1])] {
        let p = t.g.state.chain.parcel.get(p).unwrap();
        assert_eq!((p.at, p.state), (Place::Citizen(c), ParcelStatus::Delivered), "C-55");
    }
    assert_eq!(names(&events, "parcel.damaged"), 1, "C-67: once");
    assert_eq!(t.g.state.chain.parcel.get(wet).unwrap().condition, protocol::chain::Condition::Damaged);
    let refunds = events
        .iter()
        .filter(|e| matches!(e.event, Event::MoneyTransferred { reason: protocol::MoneyReason::Refund, .. }))
        .count();
    assert_eq!(refunds, 1, "C-69: damage refund once");
    let damaged = events.iter().any(|e| {
        matches!(e.event, Event::LoyaltyChanged { reason: protocol::chain::LoyaltyReason::Damaged, citizen, .. } if citizen == r[1])
    });
    assert!(damaged, "C-72: the soaked one counts as damaged");
    assert!(t.g.check_invariants().is_empty(), "{:?}", t.g.check_invariants());
}

/// C-46: a valuable nobody takes stays in the van and waits in the store;
/// later tours leave it there.
#[test]
fn valuable_comes_back_and_waits() {
    let mut t = town(true);
    let r = t.residents(2);
    t.away(r[0], true);
    let v = t.parcel(r[1], r[0], "s", true);
    t.run_until(|g| g.state.chain.tour.iter().next().is_some_and(|t| t.ended.is_some()));
    let p = t.g.state.chain.parcel.get(v).unwrap();
    assert_eq!(p.at, Place::Store(t.site));
    assert!(t.g.state.chain.counter.pickups.contains_key(&v), "waits for pickup");
    assert!(to_deliver(&t.g, t.site).is_empty(), "C-44: no second try");
}

/// C-07 to C-10: `route.set` changes the order of open stops only, for the
/// owner only.
#[test]
fn route_set_reorders_open_stops() {
    let mut t = town(true);
    let r = t.residents(5);
    for c in &r[1..] {
        t.parcel(r[0], *c, "xs", false);
    }
    t.run_until(|g| g.state.chain.tour.iter().next().is_some());
    let tour = t.tour().clone();
    assert!(tour.stops.len() >= 3, "{} stops", tour.stops.len());
    let mut open: Vec<TourStop> = tour.stops[1..].iter().map(|s| s.at).collect();
    open.reverse();
    let other = send(&mut t.g, FirmId(1), Command::RouteSet { tour: tour.id, stops: open.clone() });
    assert_eq!(other.unwrap_err().code, RejectCode::NotOwner, "C-08");
    let unknown = send(&mut t.g, FIRM, Command::RouteSet { tour: TourId(99), stops: open.clone() });
    assert_eq!(unknown.unwrap_err().code, RejectCode::UnknownTour, "C-09");
    let mut twice = open.clone();
    twice.push(open[0]);
    assert!(send(&mut t.g, FIRM, Command::RouteSet { tour: tour.id, stops: twice }).is_err(), "C-09: doubled");
    let with_first = vec![tour.stops[0].at];
    assert!(send(&mut t.g, FIRM, Command::RouteSet { tour: tour.id, stops: with_first }).is_err(), "C-10");
    let events = send(&mut t.g, FIRM, Command::RouteSet { tour: tour.id, stops: open.clone() }).expect("C-07");
    assert_eq!(names(&events, "route.changed"), 1);
    let now: Vec<TourStop> = t.tour().stops[1..].iter().map(|s| s.at).collect();
    assert_eq!(now, open);
}

/// C-15, C-21: the self-checks find a van that is too full and a driver in
/// two tours.
#[test]
fn self_checks_find_broken_tours() {
    let mut t = town(true);
    let r = t.residents(2);
    t.parcel(r[0], r[1], "s", false);
    t.run_until(|g| g.state.chain.tour.iter().next().is_some());
    let mut twin = t.tour().clone();
    twin.id = TourId(77);
    t.g.state.chain.tour.tours.insert(twin.id, twin);
    let found = t.g.check_invariants();
    assert!(found.iter().any(|v| v.code == "E-SIM-0142"), "{found:?}");
    t.g.state.chain.tour.tours.remove(&TourId(77));
    let site = t.site;
    let van = t.tour().vehicle;
    for _ in 0..80 {
        let id = t.parcel(r[0], r[1], "xl", false);
        let mut out = Out::new();
        assert!(parcel::move_parcel(
            &mut t.g,
            &mut out,
            Cause::Rule { rule: "test".into() },
            id,
            Place::Vehicle(van),
            FIRM,
            ParcelStatus::OutForDelivery,
            Event::TourStarted { tour: TourId(0), vehicle: van, driver: CitizenId(0) },
        )
        .is_ok());
    }
    let _ = site;
    let found = t.g.check_invariants();
    assert!(found.iter().any(|v| v.code == "E-SIM-0141"), "{found:?}");
    let _ = delivery::loyalty_permille(&t.g, r[0], FIRM);
}

/// C-20, C-39: the driver turns back before the shift ends; the stops
/// left out come back to the store and count in `tour.ended`.
#[test]
fn shift_end_sends_the_tour_home() {
    let mut t = town(true);
    let r = t.residents(80);
    for c in &r[1..] {
        t.parcel(r[0], *c, "s", false);
    }
    let events = t.run_until(|g| g.state.chain.tour.iter().next().is_some_and(|t| t.ended.is_some()));
    let tour = t.tour().clone();
    let (ended, why) = tour.ended.unwrap();
    assert_eq!(why, EndReason::ShiftEnd);
    assert!(ended <= tour.shift_end, "home {ended:?} after the shift {:?}", tour.shift_end);
    assert!(tour.missed > 0);
    let left: u32 = events
        .iter()
        .find_map(|e| match e.event {
            Event::TourEnded { left_over, .. } => Some(left_over),
            _ => None,
        })
        .unwrap();
    let missed: usize = tour.stops.iter().filter(|s| s.done.is_none()).map(|s| s.parcels.len()).sum();
    assert_eq!(left as usize, missed + tour.left_behind.len());
    assert_eq!(t.g.state.chain.parcel.at(Place::Vehicle(tour.vehicle)).count(), 0, "C-39: van empty");
    assert!(t.g.check_invariants().is_empty(), "{:?}", t.g.check_invariants());
}
