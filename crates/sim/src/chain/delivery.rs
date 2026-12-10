//! Track C (Spur C), section S3: at the door: handover, doorstep, theft, rain, loyalty.
//!
//! Owned by track C. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

pub mod rules;

use super::Out;
use super::parcel;
use crate::citizens::State as CitizenState;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::chain::{Condition, DeliveryKind, LoyaltyReason, ParcelStatus, PartyKind, Place};
use protocol::{
    Account, BuildingId, Cause, CitizenId, CountryId, Event, EventId, FirmId, MoneyReason,
    ParcelId, SiteId, Tick,
};
use rules::{Distance, Ending};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Save format of this track's state. Raise it by one whenever
/// `DeliveryState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 2;

/// State of track C. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryState {
    /// Loyalty of citizens to services; a missing pair has the start value
    /// (`loyalty.start`). Changed only by `change_loyalty`.
    pub loyalty: BTreeMap<(CitizenId, FirmId), i32>,
    /// Sum and number of the loyalty values per service and country of
    /// the citizen, for the reputation.
    pub reputation: BTreeMap<(FirmId, CountryId), (i64, u32)>,
    /// Parcels lying on a doorstep (C-54).
    pub doorstep: BTreeMap<ParcelId, OnDoorstep>,
    /// Next look at a doorstep parcel: the recipient may be home, or rain
    /// may have soaked it (C-55, C-67). Nothing else costs time per tick.
    pub wake: BTreeSet<(Tick, ParcelId)>,
    /// Valuables nobody took, waiting in a store for the recipient (C-46),
    /// with the tick they came back.
    pub awaiting: BTreeMap<ParcelId, (SiteId, Tick)>,
}

/// A parcel on a doorstep.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnDoorstep {
    pub building: BuildingId,
    pub dropped: Tick,
    pub driver: CitizenId,
    /// Soaked by rain (`parcel.damaged` reported).
    pub damaged: bool,
    /// Tick at which rain soaks it, if it does within `rain_until`.
    pub rain_at: Option<Tick>,
    /// Rain is looked at up to this tick.
    pub rain_until: Tick,
}

/// Country a citizen lives in.
fn country_of(g: &Game, citizen: CitizenId) -> Option<CountryId> {
    let city = *g.state.citizens.city.get(citizen.index())?;
    Some(g.state.cities.get(usize::from(city))?.country)
}

/// Loyalty as a value of the data range.
#[allow(dead_code)] // interface for tracks A and B, called once they are merged
pub(crate) fn loyalty(g: &Game, citizen: CitizenId, firm: FirmId) -> i32 {
    g.state
        .chain
        .delivery
        .loyalty
        .get(&(citizen, firm))
        .copied()
        .unwrap_or(g.content.chain.delivery.loyalty.start)
}

/// A loyalty value as permille of its range (0 = `loyalty.min`, 1000 =
/// `loyalty.max`).
#[allow(dead_code)] // interface for tracks A and B, called once they are merged
fn permille(g: &Game, value: i64) -> u32 {
    let l = &g.content.chain.delivery.loyalty;
    let span = i64::from(l.max) - i64::from(l.min);
    if span <= 0 {
        return 500;
    }
    ((value - i64::from(l.min)) * 1000 / span).clamp(0, 1000) as u32
}

/// Loyalty of a citizen to a service, 0 to 1000 (track A, choice of the
/// service).
#[allow(dead_code)] // interface for tracks A and B, called once they are merged
pub(crate) fn loyalty_permille(g: &Game, citizen: CitizenId, firm: FirmId) -> u32 {
    permille(g, i64::from(loyalty(g, citizen, firm)))
}

/// Reputation of a service in a country, 0 to 1000: the mean loyalty of
/// everybody there who has had a shipment from it, else the start value.
#[allow(dead_code)] // interface for tracks A and B, called once they are merged
pub(crate) fn reputation_permille(g: &Game, firm: FirmId, country: CountryId) -> u32 {
    match g.state.chain.delivery.reputation.get(&(firm, country)) {
        Some(&(sum, n)) if n > 0 => permille(g, sum / i64::from(n)),
        _ => permille(g, i64::from(g.content.chain.delivery.loyalty.start)),
    }
}

/// Change the loyalty of a citizen to a service, kept in its range, with
/// the event `loyalty.changed` and its cause. Track B uses it for
/// `QueueLeft`. A change that does not move the value still reports it.
#[allow(dead_code)] // interface for tracks A and B, called once they are merged
pub(crate) fn change_loyalty(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    citizen: CitizenId,
    firm: FirmId,
    change: i32,
    reason: LoyaltyReason,
) {
    let old = loyalty(g, citizen, firm);
    let new = rules::loyalty_apply(&g.content.chain.delivery.loyalty, old, change);
    let country = country_of(g, citizen);
    let d = &mut g.state.chain.delivery;
    let known = d.loyalty.insert((citizen, firm), new).is_some();
    if let Some(country) = country {
        let e = d.reputation.entry((firm, country)).or_insert((0, 0));
        e.0 += i64::from(new) - if known { i64::from(old) } else { 0 };
        if !known {
            e.1 += 1;
        }
    }
    out.push((
        cause,
        Event::LoyaltyChanged {
            citizen,
            firm,
            change: new - old,
            reason,
        },
    ));
}

// ----- at the door -----

/// How far a shipment travelled, by the cities of sender and recipient.
fn distance(g: &Game, p: &protocol::chain::Parcel) -> (Distance, u64) {
    let b = |id: BuildingId| g.state.buildings.get(id.index());
    let (Some(from), Some(to)) = (b(p.sender.address), b(p.recipient.address)) else {
        return (Distance::City, 0);
    };
    let metres = if from.pos.face == to.pos.face {
        from.pos.manhattan_m(to.pos)
    } else {
        0
    };
    let country = |c: protocol::CityId| g.state.cities.get(c.index()).map(|c| c.country);
    let d = if from.city == to.city {
        Distance::City
    } else if country(from.city) == country(to.city) {
        Distance::Country
    } else {
        Distance::Abroad
    };
    (d, metres)
}

/// After a shipment reached its recipient (`parcel.delivered` is `cause`):
/// loyalty of recipient and sender (C-70 to C-72), the ranking (C-76), and
/// the refund for damage (C-69).
pub(crate) fn delivered(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    id: ParcelId,
    kind: DeliveryKind,
    damaged: bool,
) {
    let Some(p) = g.state.chain.parcel.get(id).cloned() else {
        return;
    };
    let now = g.state.tick;
    let created = p.trace.first().map_or(now, |s| s.tick);
    let took = now.0.saturating_sub(created.0);
    let (dist, metres) = distance(g, &p);
    let l = &g.content.chain.delivery.loyalty;
    let expected = g
        .rules
        .clock
        .minutes_to_ticks(u64::from(l.expected_minutes[dist as usize]));
    let ending = match (damaged, kind) {
        (true, _) => Ending::Damaged,
        (_, DeliveryKind::HouseMailbox) => Ending::Mailbox,
        (_, DeliveryKind::Ramp) => Ending::Ramp,
        (_, DeliveryKind::Doorstep) => Ending::DoorstepTakenIn,
        (_, DeliveryKind::PickupPoint | DeliveryKind::BackToCounter) => Ending::PickupPoint,
        (_, DeliveryKind::HandedOver) => Ending::HandedOver,
    };
    let change = rules::loyalty_change(l, expected, took, ending);
    let reason = match ending {
        Ending::Damaged => LoyaltyReason::Damaged,
        Ending::DoorstepTakenIn => LoyaltyReason::Doorstep,
        _ if took <= expected => LoyaltyReason::Fast,
        _ => LoyaltyReason::Late,
    };
    for party in [p.recipient.kind, p.sender.kind] {
        if let PartyKind::Citizen(c) = party {
            change_loyalty(g, out, cause.clone(), c, p.service, change, reason);
        }
    }
    let seconds = took * g.rules.clock.seconds_per_tick;
    let day = g.rules.clock.day(now) as u32;
    let r = g.content.balance.ranking.clone();
    if let Some(f) = g.state.firms.get_mut(p.service.index()) {
        f.stats.delivered(&r, day, metres, seconds);
    }
    if damaged {
        refund(g, out, cause, &p, true);
    }
}

/// Book the refund of a shipment from its service to the payer of the
/// postage (C-63, C-64, C-69).
fn refund(g: &mut Game, out: &mut Out, cause: Cause, p: &protocol::chain::Parcel, damaged_only: bool) {
    let d = &g.content.chain.delivery;
    let valuable = p.add_ons.contains(&d.valuable_add_on);
    let postage = parcel::postage(g, p.service, &p.tier, &p.add_ons);
    let amount = rules::refund(&d.refund, &p.tier, postage, valuable, damaged_only);
    if amount.0 <= 0 {
        return;
    }
    let to = parcel::payer(g, p);
    parcel::book(g, out, cause, Account::Firm(p.service), to, amount, MoneyReason::Refund);
}

/// A parcel was put on a doorstep (`parcel.dropped`): watch it.
pub(crate) fn dropped(
    g: &mut Game,
    _out: &mut Out,
    id: ParcelId,
    building: BuildingId,
    driver: CitizenId,
    now: Tick,
) {
    let mut on = OnDoorstep {
        building,
        dropped: now,
        driver,
        damaged: false,
        rain_at: None,
        rain_until: now,
    };
    look_for_rain(g, &mut on, now);
    g.state.chain.delivery.doorstep.insert(id, on);
    schedule(g, id, now);
}

/// Look up to a day ahead for the first tick at which rain has soaked the
/// parcel (C-67); the weather is a pure function of place and time.
fn look_for_rain(g: &Game, on: &mut OnDoorstep, from: Tick) {
    let Some(b) = g.state.buildings.get(on.building.index()) else {
        return;
    };
    let rain = &g.content.chain.delivery.rain;
    let clock = &g.rules.clock;
    let step = clock.minutes_to_ticks(u64::from(g.worldgen().weather.change_minutes.max(1)));
    let horizon = clock.ticks_per_day;
    let after = clock.minutes_to_ticks(u64::from(rain.after_minutes));
    let terrain = g.terrain();
    let (face, x, y) = (b.pos.face, i64::from(b.pos.x_m), i64::from(b.pos.y_m));
    let spt = clock.seconds_per_tick;
    on.rain_at = rules::rain_damage_tick(from, after, step, horizon, |t| {
        terrain.weather_at(face, x, y, t.0 * spt).precipitation >= rain.min_precipitation
    });
    on.rain_until = Tick(from.0 + horizon);
}

/// Next look at a doorstep parcel: when the recipient's day changes next,
/// or rain is due, or the rain look ends.
fn schedule(g: &mut Game, id: ParcelId, now: Tick) {
    let Some(on) = g.state.chain.delivery.doorstep.get(&id) else {
        return;
    };
    let recipient = g.state.chain.parcel.get(id).and_then(|p| match p.recipient.kind {
        PartyKind::Citizen(c) => Some(c),
        _ => None,
    });
    let mut next = on.rain_until.0;
    if !on.damaged
        && let Some(r) = on.rain_at
    {
        next = next.min(r.0);
    }
    if let Some(c) = recipient
        && let Some(&t) = g.state.citizens.next_tick.get(c.index())
    {
        next = next.min(t);
    }
    let next = Tick(next.max(now.0 + 1));
    g.state.chain.delivery.wake.insert((next, id));
}

/// Every tick: only the doorstep parcels whose time has come.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    while let Some(&(at, id)) = g.state.chain.delivery.wake.first() {
        if at > tick {
            break;
        }
        g.state.chain.delivery.wake.remove(&(at, id));
        look_at(g, out, id, tick);
    }
}

fn look_at(g: &mut Game, out: &mut Out, id: ParcelId, now: Tick) {
    let Some(mut on) = g.state.chain.delivery.doorstep.remove(&id) else {
        return;
    };
    let Some(p) = g.state.chain.parcel.get(id).cloned() else {
        return;
    };
    if p.at != Place::Doorstep(on.building) || parcel::is_end(p.state) {
        return; // moved on by another rule: nothing more to watch
    }
    let dropped_cause = Cause::Rule {
        rule: format!("doorstep.{}", id.0),
    };
    // rain first: a parcel soaked in this tick is taken in soaked
    if !on.damaged && on.rain_at.is_some_and(|r| r <= now) {
        // the condition itself waits for `parcel::set_condition` of track A
        let ok = parcel::set_carrier(
            g,
            out,
            dropped_cause.clone(),
            id,
            p.carrier,
            Event::ParcelDamaged {
                parcel: id,
                at: p.at,
                carrier: p.carrier,
                condition: Condition::Damaged,
            },
        )
        .is_ok();
        if ok {
            on.damaged = true;
        }
    }
    if !on.damaged && on.rain_at.is_none() && now >= on.rain_until {
        look_for_rain(g, &mut on, now);
    }
    if let PartyKind::Citizen(c) = p.recipient.kind {
        let i = c.index();
        let cz = &g.state.citizens;
        let home = cz.home.get(i).copied();
        let in_house = CitizenState::from_u8(cz.state[i]) == CitizenState::AtHome
            && Some(cz.location[i]) == home;
        if in_house {
            let taken = parcel::next_event_id(g, out);
            let ok = parcel::move_parcel(
                g,
                out,
                dropped_cause,
                id,
                Place::Citizen(c),
                p.carrier,
                ParcelStatus::Delivered,
                Event::ParcelDelivered {
                    parcel: id,
                    at: Place::Citizen(c),
                    carrier: p.carrier,
                    kind: DeliveryKind::Doorstep,
                },
            )
            .is_ok();
            if ok {
                delivered(g, out, Cause::Event { id: taken }, id, DeliveryKind::Doorstep, on.damaged);
                return;
            }
        }
    }
    g.state.chain.delivery.doorstep.insert(id, on);
    schedule(g, id, now);
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let l = &g.content.chain.delivery.loyalty;
    let d = &g.state.chain.delivery;
    let mut sums: BTreeMap<(FirmId, CountryId), (i64, u32)> = BTreeMap::new();
    for (&(citizen, firm), &v) in &d.loyalty {
        if v < l.min || v > l.max {
            out.push(violation(g, format!("loyalty of citizen {} to firm {} is {v}", citizen.0, firm.0)));
        }
        if let Some(country) = country_of(g, citizen) {
            let e = sums.entry((firm, country)).or_insert((0, 0));
            e.0 += i64::from(v);
            e.1 += 1;
        }
    }
    if sums != d.reputation {
        out.push(violation(g, "reputation sums differ from the loyalty values".into()));
    }
}

fn violation(g: &Game, message: String) -> InvariantViolation {
    InvariantViolation {
        code: "E-SIM-0140",
        rule: "loyalty.in_range",
        tick: g.state.tick.0,
        message,
    }
}

// Events of this track: `parcel.delivered`, `parcel.dropped`, `parcel.stolen`, `parcel.damaged`, `parcel.returned`, `loyalty.changed`.

#[cfg(all(test, feature = "testkit"))]
mod tests {
    use super::*;
    use crate::chain::testkit::World;

    /// C-74 (part): loyalty stays in range, the reputation follows, the
    /// self-check finds a value out of range.
    #[test]
    fn loyalty_and_reputation() {
        let mut g = World::City.game(2, crate::chain::tour::test_content()).expect("game");
        let (c, f) = (CitizenId(0), FirmId(0));
        let country = country_of(&g, c).expect("country");
        let start = reputation_permille(&g, f, country);
        assert_eq!(loyalty_permille(&g, c, f), start);
        let mut out = Out::new();
        let max = g.content.chain.delivery.loyalty.max;
        change_loyalty(&mut g, &mut out, Cause::Rule { rule: "test".into() }, c, f, 10 * max, LoyaltyReason::Fast);
        assert_eq!(loyalty(&g, c, f), max);
        assert_eq!(loyalty_permille(&g, c, f), 1000);
        assert_eq!(reputation_permille(&g, f, country), 1000);
        assert!(matches!(out[0].1, Event::LoyaltyChanged { change, .. } if change == max - g.content.chain.delivery.loyalty.start));
        let mut found = Vec::new();
        check(&g, &mut found);
        assert!(found.is_empty(), "{found:?}");
        g.state.chain.delivery.loyalty.insert((c, f), max + 1);
        check(&g, &mut found);
        assert!(found.iter().any(|v| v.code == "E-SIM-0140"));
    }
}
