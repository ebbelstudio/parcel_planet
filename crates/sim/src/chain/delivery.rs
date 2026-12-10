//! Track C (Spur C), section S3: at the door: handover, doorstep, theft, rain, loyalty.
//!
//! Owned by track C. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

pub mod rules;

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::chain::LoyaltyReason;
use protocol::{Cause, CitizenId, CountryId, Event, EventId, FirmId, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `DeliveryState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// State of track C. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryState {
    /// Loyalty of citizens to services; a missing pair has the start value
    /// (`loyalty.start`). Changed only by `change_loyalty`.
    pub loyalty: BTreeMap<(CitizenId, FirmId), i32>,
    /// Sum and number of the loyalty values per service and country of
    /// the citizen, for the reputation.
    pub reputation: BTreeMap<(FirmId, CountryId), (i64, u32)>,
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

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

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
