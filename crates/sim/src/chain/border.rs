//! Track H (Spur H), section S6 and S7: customs (`crate::customs`) joined
//! to units, and the rule where a firm's shipments into a country end.
//!
//! A unit is cleared once, as a whole, when it reaches the destination
//! country of its shipments: at the harbour, station or airport for ships,
//! trains and planes (`present`, called by `terminal.rs` after unloading).
//! Its shipments wait in the shared public lane of that post
//! (`customs::Lane`, the waiting firms in turn); when the last one is
//! through, the clearance time of the post follows once (shorter for a
//! known shipper). Then all of them are cleared in the same tick, the
//! carrier pays the fee of every shipment to the treasury of the country,
//! and the unit is ready in the yard. Shipments that only pass through the
//! country get the short transit check and no fee; within one country there
//! is never customs.
//!
//! A part of the shipments is inspected by a fixed roll; until smugglers
//! exist that costs nothing, and only shipments a test state marks as
//! contraband are seized (Keith, 10.12.2026, question 57). A seized
//! shipment pays no fee.
//!
//! Owned by track H.

use super::Out;
use super::terminal::{Shipment, Stage};
use super::voyage;
use crate::customs::{self, Delivery, Lane, Mode};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::rng::roll_below;
use protocol::chain::{AcceptRefusal, Place, TransportMode};
use protocol::{
    Account, Cause, Cents, CityId, CountryId, Event, EventId, FirmId, MoneyReason, Tick, UnitId,
};
use serde::{Deserialize, Serialize};

/// Save format of this track's state. Raise it by one whenever
/// `BorderState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

const RULE_CUSTOMS: &str = "customs.clearance";
/// Stream of the inspection roll.
const INSPECT_STREAM: u64 = u64::from_le_bytes(*b"inspect\0");

/// A unit at a customs post.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub unit: UnitId,
    pub firm: FirmId,
    /// Shipments of the unit still in the lane.
    pub left: u32,
    /// Minute it arrived.
    pub since_minute: u64,
    /// Minute it is cleared, once its last shipment is through the lane.
    pub done_minute: Option<u64>,
    /// Only a transit check, no clearance.
    pub transit_only: bool,
}

/// The public customs post of one mode in one city.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub city: CityId,
    pub mode: TransportMode,
    pub country: CountryId,
    pub lane: Lane,
    /// In order of arrival.
    pub waiting: Vec<Waiting>,
}

/// A seized shipment, kept for `parcel.trace`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seized {
    pub shipment: Shipment,
    pub unit: UnitId,
    pub carrier: FirmId,
    pub at: Tick,
}

/// State of track H's customs. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BorderState {
    pub posts: Vec<Post>,
    pub seized: Vec<Seized>,
    /// Last game minute the lanes were advanced to.
    pub minute: u64,
}

pub(crate) fn customs_mode(m: TransportMode) -> Mode {
    match m {
        TransportMode::Road => Mode::Road,
        TransportMode::Rail => Mode::Rail,
        TransportMode::Sea => Mode::Sea,
        TransportMode::Air => Mode::Air,
    }
}

/// What customs does with the shipments of a unit entering `here`: the
/// number to clear, and whether any only pass through.
pub fn sort_shipments(shipments: &[Shipment], here: CountryId) -> (u32, bool) {
    let clear = shipments
        .iter()
        .filter(|s| s.dest == here && s.origin != here)
        .count() as u32;
    let transit = shipments.iter().any(|s| s.dest != here && s.origin != here);
    (clear, transit)
}

/// Whether a shipment is inspected: a fixed roll from the world seed and
/// the shipment.
pub fn inspected(seed: u64, inspect_permille: u32, parcel: u64) -> bool {
    roll_below(seed, INSPECT_STREAM, parcel, 0, 1000) < u64::from(inspect_permille)
}

/// The unit in yard `y` was unloaded at its far end: present it to customs.
pub(crate) fn present(g: &mut Game, y: usize, unit: UnitId, tick: Tick, out: &mut Out) {
    let (city, mode) = {
        let yd = &g.state.chain.terminal.yards[y];
        (yd.city, yd.mode)
    };
    let here = g.state.cities[city.index()].country;
    let Some(u) = g.state.chain.terminal.yards[y].units.iter().find(|u| u.unit == unit) else {
        return;
    };
    let firm = u.firm;
    let (clear, transit) = sort_shipments(&u.shipments, here);
    if clear == 0 && !transit {
        set_stage(g, y, unit, Stage::Ready, tick);
        return;
    }
    let minute = minute_of(g, tick);
    let p = post_index(g, city, mode, here);
    let post = &mut g.state.chain.border.posts[p];
    if clear > 0 {
        post.lane.arrive(firm, clear, minute);
        out.push((
            Cause::Rule {
                rule: RULE_CUSTOMS.into(),
            },
            Event::CustomsArrived {
                unit,
                country: here,
                parcels: clear,
            },
        ));
    }
    post.waiting.push(Waiting {
        unit,
        firm,
        left: clear,
        since_minute: minute,
        done_minute: (clear == 0).then_some(minute),
        transit_only: clear == 0,
    });
}

fn minute_of(g: &Game, tick: Tick) -> u64 {
    tick.0 * g.rules.clock.seconds_per_tick / 60
}

fn post_index(g: &mut Game, city: CityId, mode: TransportMode, country: CountryId) -> usize {
    let posts = &mut g.state.chain.border.posts;
    if let Some(i) = posts.iter().position(|p| p.city == city && p.mode == mode) {
        return i;
    }
    posts.push(Post {
        city,
        mode,
        country,
        lane: Lane::default(),
        waiting: Vec::new(),
    });
    posts.len() - 1
}

fn set_stage(g: &mut Game, y: usize, unit: UnitId, stage: Stage, tick: Tick) {
    if let Some(u) = g.state.chain.terminal.yards[y].units.iter_mut().find(|u| u.unit == unit) {
        u.stage = stage;
        u.since = tick;
    }
}

/// Every tick: at each new game minute the lanes clear and units whose
/// clearance time is over are cleared.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    let now = minute_of(g, tick);
    let last = g.state.chain.border.minute;
    if now <= last {
        return;
    }
    g.state.chain.border.minute = now;
    if g.state.chain.border.posts.iter().all(|p| p.waiting.is_empty()) {
        return;
    }
    let minutes = (now - last).min(u64::from(u32::MAX)) as u32;
    let content = g.content.clone();
    let b = &content.balance.customs;
    for p in 0..g.state.chain.border.posts.len() {
        let (mode, country) = {
            let post = &g.state.chain.border.posts[p];
            (post.mode, post.country)
        };
        let cm = customs_mode(mode);
        // the lane
        let released = g.state.chain.border.posts[p].lane.advance(cm.per_hour(b), minutes, now);
        for r in released {
            // the clearance time follows once per unit
            let known = customs::rights(&g.state.licensing, r.firm, home(g, r.firm), country).known_shipper;
            let base = cm.clearance_minutes(b);
            let mins = if known {
                (base * b.trusted_time_permille).div_ceil(1000)
            } else {
                base
            };
            let mut n = r.shipments;
            for w in g.state.chain.border.posts[p]
                .waiting
                .iter_mut()
                .filter(|w| w.firm == r.firm && w.left > 0)
            {
                let take = n.min(w.left);
                w.left -= take;
                n -= take;
                if w.left == 0 {
                    w.done_minute = Some(now + u64::from(mins));
                }
                if n == 0 {
                    break;
                }
            }
        }
        // units through
        let done: Vec<Waiting> = {
            let post = &mut g.state.chain.border.posts[p];
            let (d, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut post.waiting)
                .into_iter()
                .partition(|w| {
                    w.done_minute.is_some_and(|m| {
                        m + if w.transit_only {
                            u64::from(b.transit_check_minutes)
                        } else {
                            0
                        } <= now
                    })
                });
            post.waiting = keep;
            d
        };
        for w in done {
            clear_unit(g, p, w, tick, now, out);
        }
    }
}

fn home(g: &Game, firm: FirmId) -> CountryId {
    g.home_country(firm)
}

fn clear_unit(g: &mut Game, p: usize, w: Waiting, tick: Tick, now: u64, out: &mut Out) {
    let (city, mode, country) = {
        let post = &g.state.chain.border.posts[p];
        (post.city, post.mode, post.country)
    };
    let Some(y) = g
        .state
        .chain
        .terminal
        .yards
        .iter()
        .position(|yd| yd.city == city && yd.mode == mode)
    else {
        return;
    };
    let cause = Cause::Rule {
        rule: RULE_CUSTOMS.into(),
    };
    if w.transit_only {
        set_stage(g, y, w.unit, Stage::Ready, tick);
        return;
    }
    let content = g.content.clone();
    let b = &content.balance.customs;
    let seed = g.state.settings.seed;
    let Some(u) = g.state.chain.terminal.yards[y].units.iter_mut().find(|u| u.unit == w.unit) else {
        return;
    };
    let mut fee = 0i64;
    let mut seized = Vec::new();
    let mut kept = Vec::new();
    for s in std::mem::take(&mut u.shipments) {
        let due = s.dest == country && s.origin != country;
        if due && s.contraband && inspected(seed, b.inspect_permille, u64::from(s.parcel.0)) {
            seized.push(s);
            continue;
        }
        if due {
            fee += customs::fee_cents(b, seed, country, &s.tier).unwrap_or(0);
        }
        kept.push(s);
    }
    u.shipments = kept;
    u.stage = Stage::Ready;
    u.since = tick;
    let firm = u.firm;
    for s in seized {
        out.push((
            cause.clone(),
            Event::CustomsSeized {
                parcel: s.parcel,
                at: Place::Unit(w.unit),
                carrier: firm,
                country,
            },
        ));
        g.state.chain.border.seized.push(Seized {
            shipment: s,
            unit: w.unit,
            carrier: firm,
            at: tick,
        });
    }
    let fee = Cents(fee);
    if fee.0 > 0 {
        let money = voyage::pay(g, Account::Firm(firm), Account::Country(country), fee, MoneyReason::CustomsFee);
        out.push((cause.clone(), money));
    }
    let wait_minutes = now.saturating_sub(w.since_minute);
    let wait_ticks = (wait_minutes * 60 / g.rules.clock.seconds_per_tick) as u32;
    out.push((
        cause,
        Event::CustomsCleared {
            unit: w.unit,
            country,
            fee,
            wait_ticks,
        },
    ));
}

/// How shipments of `firm` reach recipients in `country`: itself, by
/// handover at the foreign post office, or not at all.
pub fn delivery(g: &Game, firm: FirmId, country: CountryId) -> Delivery {
    customs::rights(&g.state.licensing, firm, g.home_country(firm), country).delivery
}

/// Track B asks this before accepting a shipment of `service` into
/// `country`: without a way there the acceptance is refused with
/// `no_route` (Störfall 7).
pub fn accept_check(g: &Game, service: FirmId, country: CountryId) -> Result<(), AcceptRefusal> {
    match delivery(g, service, country) {
        Delivery::NoRoute => Err(AcceptRefusal::NoRoute),
        Delivery::Own | Delivery::Handover => Ok(()),
    }
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks: a unit at customs is waiting at a post, and a post's lane
/// holds exactly the shipments its units still have in it.
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let posts = &g.state.chain.border.posts;
    for y in &g.state.chain.terminal.yards {
        for u in y.units.iter().filter(|u| u.stage == Stage::Customs) {
            let waiting = posts
                .iter()
                .any(|p| p.city == y.city && p.mode == y.mode && p.waiting.iter().any(|w| w.unit == u.unit));
            if !waiting {
                out.push(InvariantViolation {
                    code: "E-SIM-0203",
                    rule: "customs.unit_at_a_post",
                    tick: g.state.tick.0,
                    message: format!("unit {} is at customs in city {} but at no post", u.unit.0, y.city.0),
                });
            }
        }
    }
    for p in posts {
        let left: u64 = p.waiting.iter().map(|w| u64::from(w.left)).sum();
        if left != p.lane.waiting_shipments() {
            out.push(InvariantViolation {
                code: "E-SIM-0204",
                rule: "customs.lane_matches_units",
                tick: g.state.tick.0,
                message: format!(
                    "customs of {:?} in city {}: {} shipments in the lane, units still have {}",
                    p.mode,
                    p.city.0,
                    p.lane.waiting_shipments(),
                    left
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::ParcelId;
    use protocol::ids::ParcelTierId;

    fn s(origin: u16, dest: u16) -> Shipment {
        Shipment {
            parcel: ParcelId(1),
            tier: ParcelTierId::new("s").unwrap(),
            origin: CountryId(origin),
            dest: CountryId(dest),
            contraband: false,
        }
    }

    // H-42, H-43
    #[test]
    fn only_shipments_for_this_country_are_cleared() {
        let here = CountryId(1);
        // into the country: cleared
        assert_eq!(sort_shipments(&[s(0, 1), s(0, 1)], here), (2, false));
        // domestic: nothing
        assert_eq!(sort_shipments(&[s(1, 1)], here), (0, false));
        // passing through: a check only
        assert_eq!(sort_shipments(&[s(0, 2)], here), (0, true));
        // back home: nothing
        assert_eq!(sort_shipments(&[s(1, 0)], here), (0, false));
    }

    // H-44
    #[test]
    fn the_inspection_roll_is_fixed_and_near_its_share() {
        let n = (0..10_000u64).filter(|&p| inspected(7, 50, p)).count();
        assert!((400..=600).contains(&n), "{n}");
        let again = (0..10_000u64).filter(|&p| inspected(7, 50, p)).count();
        assert_eq!(n, again);
    }
}
