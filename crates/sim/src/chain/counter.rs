//! Track B (Spur B), section S1, S2: counters, queues, store, mailboxes and lockers at acceptance.
//!
//! Owned by track B. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! A citizen who reaches an acceptance point calls `arrive` (counter, with a
//! queue) or `drop_in` (mailbox and locker, at once). The counter serves one
//! customer after the other per staffed post; the time is the data value per
//! tier plus add-on (`balance/sites.ron`). Who leaves without being served
//! (closed, waited too long, refused) is listed in `turned_away` for the
//! citizen's day plan, which plans the next attempt.
//!
//! Places: the store of a site is `Place::Store(site)`, its mailbox
//! `Place::Part { site, part: MAILBOX }` and its locker
//! `Place::Part { site, part: LOCKER }` until track K reports part numbers.
//!
//! Interfaces for the other tracks:
//! - `store`, `mailbox`, `locker`: what lies where (track C);
//! - `take`: hand shipments over to a tour (track C);
//! - `store_free_cells`, `cells_of`: room in the store.
//!
//! Work per tick only for sites with someone in the queue (`queues` holds
//! no empty entry), so sites without customers cost nothing (B-88).

use super::parcel::{self, ParcelError};
use super::site::{self, Ground, rules};
use super::staff;
use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use content::ShipmentKind;
use protocol::chain::{AcceptRefusal, ParcelStatus, Place, SiteRole};
use protocol::{
    Account, Cause, Cents, CitizenId, Event, EventId, FirmId, MoneyReason, ParcelId,
    PartNo, SiteId, Tick,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Save format of this track's state. Raise it by one whenever
/// `CounterState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// Part number of a site's mailbox and locker until track K gives real ones.
pub const MAILBOX: PartNo = PartNo(0);
pub const LOCKER: PartNo = PartNo(1);

/// Place of a site's mailbox and locker.
pub fn mailbox_place(site: SiteId) -> Place {
    Place::Part { site, part: MAILBOX, offset_dm: 0 }
}

pub fn locker_place(site: SiteId) -> Place {
    Place::Part { site, part: LOCKER, offset_dm: 0 }
}

/// Add-on that only a staffed counter takes (question B 8).
const VALUABLE: &str = "valuable";

/// State of track B. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterState {
    /// Queues of the counters; only sites with someone in them.
    pub queues: BTreeMap<SiteId, Queue>,
    /// Shipments in the store of a site, in order of arrival.
    pub stores: BTreeMap<SiteId, Vec<ParcelId>>,
    /// Letters in the mailbox of a site.
    pub mailboxes: BTreeMap<SiteId, Vec<ParcelId>>,
    /// Shipments in the locker of a site with the tier of their compartment.
    pub lockers: BTreeMap<SiteId, Vec<(ParcelId, protocol::ParcelTierId)>>,
    /// Shipments waiting at a site for their recipient (in the store or
    /// the locker, listed there too).
    pub pickups: BTreeMap<ParcelId, Pickup>,
    /// Citizens who left an acceptance point without handing everything in,
    /// for their day plan; cleared by whoever plans the next attempt.
    pub turned_away: Vec<TurnedAway>,
}

/// A shipment that waits at a site for its recipient.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pickup {
    pub site: SiteId,
    pub recipient: CitizenId,
    /// Tick it was put there; after `pickup_days` it goes back (question B 9).
    pub since: Tick,
}

/// Why `put_for_pickup` could not take a shipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRoom {
    /// No site, or not one of the carrier's acceptance points.
    NotHere,
    /// Neither a fitting compartment nor room in the store (B-59, B-63).
    Full,
}

/// Customers of one site: waiting in order of arrival, and at the counters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    pub waiting: VecDeque<Visit>,
    /// Being served, with the tick the service ends.
    pub serving: Vec<(Visit, Tick)>,
}

/// One customer with the shipments they hand in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    pub citizen: CitizenId,
    pub parcels: Vec<ParcelId>,
    pub arrived: Tick,
}

/// Why a citizen went away with shipments still in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Outside the opening hours, or nobody at the counter (B-45, B-68).
    Closed,
    /// Waited longer than `queue_patience_minutes` (B-32).
    Patience,
    /// The payer could not pay the postage (B-35).
    CannotPay,
    /// Refused with a reason of `parcel.accept.rejected`.
    Refused(AcceptRefusal),
    /// A valuable shipment goes to a staffed counter only (B-60).
    CounterOnly,
}

impl Why {
    /// Reason of `parcel.accept.rejected`.
    pub fn refusal(self) -> AcceptRefusal {
        match self {
            Why::Closed => AcceptRefusal::Closed,
            Why::Patience => AcceptRefusal::QueueLeft,
            Why::CannotPay => AcceptRefusal::CannotPay,
            Why::Refused(r) => r,
            Why::CounterOnly => AcceptRefusal::CounterOnly,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnedAway {
    pub citizen: CitizenId,
    pub site: SiteId,
    pub parcels: Vec<ParcelId>,
    pub why: Why,
    pub tick: Tick,
}

/// What happened when a citizen reached a counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// In the queue (or straight at a free counter on the next tick).
    Queued,
    /// Went away at once (`turned_away` has the entry).
    Away(Why),
    /// Nothing to hand in: no shipment of theirs waiting to be accepted.
    Nothing,
}

// ----- reading (interface for track C) -----

/// Shipments in the store of a site.
pub fn store(g: &Game, id: SiteId) -> &[ParcelId] {
    g.state.chain.counter.stores.get(&id).map_or(&[], Vec::as_slice)
}

/// Letters in the mailbox of a site.
pub fn mailbox(g: &Game, id: SiteId) -> &[ParcelId] {
    g.state.chain.counter.mailboxes.get(&id).map_or(&[], Vec::as_slice)
}

/// Shipments in the locker of a site.
pub fn locker(g: &Game, id: SiteId) -> Vec<ParcelId> {
    g.state
        .chain
        .counter
        .lockers
        .get(&id)
        .map_or_else(Vec::new, |l| l.iter().map(|(p, _)| *p).collect())
}

/// Compartments of the locker of a site per tier: used and total.
pub fn locker_rows(g: &Game, id: SiteId) -> Vec<protocol::chain::LockerRow> {
    let modules = site::site(g, id).map_or(0, |s| s.contents.lockers);
    if modules == 0 {
        return Vec::new();
    }
    let used = g.state.chain.counter.lockers.get(&id);
    rules(g)
        .locker_compartments
        .iter()
        .map(|t| protocol::chain::LockerRow {
            tier: t.tier.clone(),
            used: used.map_or(0, |l| l.iter().filter(|(_, c)| *c == t.tier).count()) as u16,
            total: (t.count * u32::from(modules)).min(u32::from(u16::MAX)) as u16,
        })
        .collect()
}

/// Sites, posts and shipments kept at sites (B-89). `perf.counts` may
/// name them once the chain has a way into it besides its one query hook
/// (guard `chain_has_one_hook`).
pub fn counts(g: &Game) -> serde_json::Value {
    let c = &g.state.chain.counter;
    let kept = |m: &BTreeMap<SiteId, Vec<ParcelId>>| m.values().map(Vec::len).sum::<usize>();
    serde_json::json!({
        "sites": g.state.chain.site.sites.len(),
        "posts_filled": g.state.chain.staff.jobs.len(),
        "in_stores": kept(&c.stores),
        "in_mailboxes": kept(&c.mailboxes),
        "in_lockers": c.lockers.values().map(Vec::len).sum::<usize>(),
        "pickups": c.pickups.len(),
        "queued": c.queues.values().map(|q| q.waiting.len() + q.serving.len()).sum::<usize>(),
    })
}

/// Customers waiting at a site, in order.
pub fn queue(g: &Game, id: SiteId) -> Vec<CitizenId> {
    g.state
        .chain
        .counter
        .queues
        .get(&id)
        .map_or_else(Vec::new, |q| q.waiting.iter().map(|v| v.citizen).collect())
}

/// Customers at the counters of a site now.
pub fn serving(g: &Game, id: SiteId) -> Vec<CitizenId> {
    g.state
        .chain
        .counter
        .queues
        .get(&id)
        .map_or_else(Vec::new, |q| q.serving.iter().map(|(v, _)| v.citizen).collect())
}

fn is_letter(g: &Game, tier: &protocol::ParcelTierId) -> bool {
    g.content
        .parcel_tiers
        .get(tier)
        .is_some_and(|t| t.kind == ShipmentKind::Letter)
}

/// Store cells of `n` shipments of a tier: parcels by `store_cells_by_tier`,
/// letters `letters_per_cell` to a cell.
fn cells_for(g: &Game, tier: &protocol::ParcelTierId, letters: u32) -> u32 {
    if is_letter(g, tier) {
        letters.div_ceil(rules(g).letters_per_cell.max(1))
    } else {
        rules(g)
            .store_cells_by_tier
            .iter()
            .find(|t| &t.tier == tier)
            .map_or(1, |t| t.cells)
    }
}

/// Cells the store of a site uses now.
pub fn store_used(g: &Game, id: SiteId) -> u32 {
    let mut letters = 0;
    let mut cells = 0;
    let mut letter_tier = None;
    for p in store(g, id).iter().filter_map(|&p| g.state.chain.parcel.get(p)) {
        if is_letter(g, &p.tier) {
            letters += 1;
            letter_tier = Some(p.tier.clone());
        } else {
            cells += cells_for(g, &p.tier, 0);
        }
    }
    cells + letter_tier.map_or(0, |t| cells_for(g, &t, letters))
}

/// Free cells in the store of a site.
pub fn store_free_cells(g: &Game, id: SiteId) -> u32 {
    let cap = site::site(g, id).map_or(0, |s| s.contents.store_cells);
    cap.saturating_sub(store_used(g, id))
}

/// True if one more shipment of `tier` fits into the store (B-38, B-40).
fn fits_store(g: &Game, id: SiteId, tier: &protocol::ParcelTierId) -> bool {
    let cap = site::site(g, id).map_or(0, |s| s.contents.store_cells);
    let used = store_used(g, id);
    let extra = if is_letter(g, tier) {
        let letters = store(g, id)
            .iter()
            .filter_map(|&p| g.state.chain.parcel.get(p))
            .filter(|p| is_letter(g, &p.tier))
            .count() as u32;
        cells_for(g, tier, letters + 1) - cells_for(g, tier, letters)
    } else {
        cells_for(g, tier, 0)
    };
    used + extra <= cap
}

/// Service time of one visit in ticks: per shipment the time of its tier
/// plus each add-on (B-28, B-33).
pub fn service_ticks(g: &Game, parcels: &[ParcelId]) -> u64 {
    let r = rules(g);
    let mut seconds = 0u64;
    for p in parcels.iter().filter_map(|&p| g.state.chain.parcel.get(p)) {
        seconds += r
            .service_seconds_by_tier
            .iter()
            .find(|t| t.tier == p.tier)
            .map_or(0, |t| u64::from(t.seconds));
        for a in &p.add_ons {
            seconds += r
                .service_seconds_by_add_on
                .iter()
                .find(|x| &x.add_on == a)
                .map_or(0, |x| u64::from(x.seconds));
        }
    }
    seconds.div_ceil(g.rules.clock.seconds_per_tick.max(1)).max(1)
}

// ----- arriving -----

/// Shipments of `citizen` that wait to be accepted by `service` (created,
/// with the citizen, not twice: B-87).
fn handable(g: &Game, citizen: CitizenId, service: FirmId, parcels: &[ParcelId]) -> Vec<ParcelId> {
    let mut out: Vec<ParcelId> = parcels
        .iter()
        .copied()
        .filter(|&id| hands_in(g, citizen, service, id))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn hands_in(g: &Game, citizen: CitizenId, service: FirmId, id: ParcelId) -> bool {
    g.state.chain.parcel.get(id).is_some_and(|p| {
        p.state == ParcelStatus::Created && p.at == Place::Citizen(citizen) && p.service == service
    })
}

/// Shipments that wait at the store of a site for `citizen` (collected at
/// the counter; those in the locker come out at once with `collect`).
fn waiting_in_store(g: &Game, citizen: CitizenId, id: SiteId) -> Vec<ParcelId> {
    g.state
        .chain
        .counter
        .pickups
        .iter()
        .filter(|(p, w)| {
            w.site == id
                && w.recipient == citizen
                && g.state.chain.parcel.get(**p).is_some_and(|x| x.at == Place::Store(id))
        })
        .map(|(p, _)| *p)
        .collect()
}

/// True if counters of the site take customers now: open, role
/// `acceptance`, a counter, someone at it (B-11, B-45, B-68).
fn counter_open(g: &Game, id: SiteId, tick: Tick) -> bool {
    site::site(g, id).is_some_and(|s| s.contents.counters > 0)
        && site::has_role(g, id, SiteRole::Acceptance)
        && site::is_open(g, id, tick)
        && staff::staffed_now(g, id, tick) > 0
}

/// A citizen reaches the counter of a site with shipments to hand in. They
/// join the queue, or turn away at once when the counter is closed.
pub fn arrive(
    g: &mut Game,
    out: &mut Out,
    citizen: CitizenId,
    id: SiteId,
    parcels: &[ParcelId],
) -> Arrival {
    let tick = g.state.tick;
    let Some(firm) = site::site(g, id).map(|s| s.firm) else {
        return Arrival::Nothing;
    };
    let mut parcels = handable(g, citizen, firm, parcels);
    parcels.extend(waiting_in_store(g, citizen, id));
    if parcels.is_empty() {
        return Arrival::Nothing;
    }
    let already = g.state.chain.counter.queues.get(&id).is_some_and(|q| {
        q.waiting.iter().any(|v| v.citizen == citizen)
            || q.serving.iter().any(|(v, _)| v.citizen == citizen)
    });
    if already {
        return Arrival::Nothing;
    }
    if !counter_open(g, id, tick) {
        away(g, out, arrived_cause(), citizen, id, parcels, Why::Closed);
        return Arrival::Away(Why::Closed);
    }
    g.state
        .chain
        .counter
        .queues
        .entry(id)
        .or_default()
        .waiting
        .push_back(Visit {
            citizen,
            parcels,
            arrived: tick,
        });
    Arrival::Queued
}

fn arrived_cause() -> Cause {
    Cause::Rule {
        rule: "counter.arrived".into(),
    }
}

/// A citizen leaves with shipments in hand: `parcel.accept.rejected` for
/// each shipment still to be handed in (not for pickups), and an entry in
/// `turned_away` for the day plan.
fn away(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    citizen: CitizenId,
    site: SiteId,
    parcels: Vec<ParcelId>,
    why: Why,
) {
    let tick = g.state.tick;
    for &p in &parcels {
        let Some(x) = g.state.chain.parcel.get(p) else {
            continue;
        };
        if x.state != ParcelStatus::Created {
            continue;
        }
        out.push((
            cause.clone(),
            Event::ParcelAcceptRejected {
                parcel: p,
                at: x.at,
                carrier: x.carrier,
                reason: why.refusal(),
                site,
                service: x.service,
            },
        ));
    }
    g.state.chain.counter.turned_away.push(TurnedAway {
        citizen,
        site,
        parcels,
        why,
        tick,
    });
}

/// A citizen drops a shipment into the mailbox or the locker of a site:
/// accepted at once, around the clock, without staff and queue (B-48,
/// B-51, B-55, B-56). Refused: parcels at a mailbox, valuables, full.
pub fn drop_in(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    citizen: CitizenId,
    id: SiteId,
    parcel_id: ParcelId,
) -> Result<(), Why> {
    let Some(s) = site::site(g, id) else {
        return Err(Why::Closed);
    };
    let (firm, contents, closing) = (s.firm, s.contents.clone(), s.closing);
    if closing || handable(g, citizen, firm, &[parcel_id]).is_empty() {
        return Err(Why::Closed);
    }
    let p = g.state.chain.parcel.get(parcel_id).expect("handable");
    let (tier, valuable) = (p.tier.clone(), p.add_ons.iter().any(|a| a.as_str() == VALUABLE));
    let letter = is_letter(g, &tier);
    let why = if valuable {
        Err(Why::CounterOnly)
    } else if letter && contents.mailboxes > 0 {
        let room = rules(g).mailbox_letters * u32::from(contents.mailboxes);
        if mailbox(g, id).len() as u32 >= room {
            Err(Why::Refused(AcceptRefusal::MailboxFull))
        } else {
            Ok(mailbox_place(id))
        }
    } else if contents.lockers > 0 {
        match free_compartment(g, id, &tier, contents.lockers) {
            Some(_) => Ok(locker_place(id)),
            None => Err(Why::Refused(AcceptRefusal::LockerFull)),
        }
    } else if contents.mailboxes > 0 {
        Err(Why::Refused(AcceptRefusal::LettersOnly))
    } else {
        Err(Why::Closed)
    };
    let at = match why {
        Ok(at) => at,
        Err(why) => {
            away(g, out, cause, citizen, id, vec![parcel_id], why);
            return Err(why);
        }
    };
    match parcel::accept(g, out, cause.clone(), parcel_id, id, at) {
        Ok(_) => {
            let c = &mut g.state.chain.counter;
            if at == mailbox_place(id) {
                c.mailboxes.entry(id).or_default().push(parcel_id);
            } else {
                let comp = free_compartment(g, id, &tier, contents.lockers).expect("checked");
                g.state.chain.counter.lockers.entry(id).or_default().push((parcel_id, comp));
            }
            Ok(())
        }
        Err(ParcelError::CannotPay { .. }) => {
            away(g, out, cause, citizen, id, vec![parcel_id], Why::CannotPay);
            Err(Why::CannotPay)
        }
        Err(_) => Err(Why::Closed),
    }
}

/// The smallest free compartment a shipment of `tier` fits into (question
/// B 7): its own tier or larger. Letters go into the smallest.
fn free_compartment(
    g: &Game,
    id: SiteId,
    tier: &protocol::ParcelTierId,
    modules: u16,
) -> Option<protocol::ParcelTierId> {
    let order = |t: &protocol::ParcelTierId| g.content.parcel_tiers.get(t).map_or(0, |x| x.order);
    let own = order(tier);
    let used = g.state.chain.counter.lockers.get(&id);
    let mut tiers: Vec<_> = rules(g).locker_compartments.iter().collect();
    tiers.sort_by_key(|t| order(&t.tier));
    tiers.into_iter().find_map(|t| {
        let taken = used.map_or(0, |l| l.iter().filter(|(_, c)| c == &t.tier).count()) as u32;
        (order(&t.tier) >= own && taken < t.count * u32::from(modules)).then(|| t.tier.clone())
    })
}

// ----- handing over (interface for track C) -----

/// Take shipments out of the store, mailbox or locker of a site and move
/// them to `to` with `carrier` and the station `event` (a tour's
/// `parcel.collected`). Never more than is there, never one twice (B-42).
/// Returns the shipments taken.
#[allow(dead_code, clippy::too_many_arguments)] // called by track C's collection tours
pub(crate) fn take(
    g: &mut Game,
    out: &mut Out,
    cause: &Cause,
    id: SiteId,
    parcels: &[ParcelId],
    to: Place,
    carrier: FirmId,
    event: impl Fn(ParcelId) -> Event,
) -> Vec<ParcelId> {
    let mut taken = Vec::new();
    for &p in parcels {
        if taken.contains(&p) {
            continue;
        }
        let c = &g.state.chain.counter;
        let held = c.stores.get(&id).is_some_and(|v| v.contains(&p))
            || c.mailboxes.get(&id).is_some_and(|v| v.contains(&p))
            || c.lockers.get(&id).is_some_and(|v| v.iter().any(|(x, _)| *x == p));
        if !held {
            continue;
        }
        let state = g.state.chain.parcel.get(p).map_or(ParcelStatus::Accepted, |x| x.state);
        if parcel::move_parcel(g, out, cause.clone(), p, to, carrier, state, event(p)).is_ok() {
            let c = &mut g.state.chain.counter;
            for v in [c.stores.get_mut(&id), c.mailboxes.get_mut(&id)].into_iter().flatten() {
                v.retain(|x| *x != p);
            }
            if let Some(l) = c.lockers.get_mut(&id) {
                l.retain(|(x, _)| *x != p);
            }
            c.pickups.remove(&p);
            taken.push(p);
        }
    }
    let c = &mut g.state.chain.counter;
    c.stores.retain(|_, v| !v.is_empty());
    c.mailboxes.retain(|_, v| !v.is_empty());
    c.lockers.retain(|_, v| !v.is_empty());
    taken
}

/// True if nothing lies in the site and nobody waits (closing, B-73).
pub fn is_empty(g: &Game, id: SiteId) -> bool {
    let c = &g.state.chain.counter;
    !c.queues.contains_key(&id)
        && !c.stores.contains_key(&id)
        && !c.mailboxes.contains_key(&id)
        && !c.lockers.contains_key(&id)
}

/// A citizen arrived at a building (track 0's hook, from the daily plan):
/// at every acceptance site of the building they hand in what they carry
/// for its firm (counter queue, else mailbox or locker) and take what waits
/// for them in the locker; pickups in the store go through the counter.
pub(crate) fn citizen_arrived(g: &mut Game, citizen: CitizenId, at: protocol::BuildingId, out: &mut Out) {
    // one firm per building (question B 3); own lots get their buildings
    // with track K
    let Some((id, firm)) = site::in_building(g, at).and_then(|id| site::site(g, id)).map(|s| (s.id, s.firm)) else {
        return;
    };
    {
        let carried: Vec<ParcelId> = g
            .state
            .chain
            .parcel
            .at(Place::Citizen(citizen))
            .filter(|p| p.state == ParcelStatus::Created && p.service == firm)
            .map(|p| p.id)
            .collect();
        let has_counter = site::site(g, id).is_some_and(|s| s.contents.counters > 0);
        if has_counter && counter_open(g, id, g.state.tick) {
            arrive(g, out, citizen, id, &carried);
        } else {
            for p in carried {
                let _ = drop_in(g, out, arrived_cause(), citizen, id, p);
            }
            if has_counter && !waiting_in_store(g, citizen, id).is_empty() {
                arrive(g, out, citizen, id, &[]);
            }
        }
        collect(g, out, arrived_cause(), citizen, id);
    }
}

// ----- pickups (interface for track C) -----

/// Put a shipment of the carrier at site `id` for `recipient` to pick up:
/// into the smallest fitting free compartment of the locker, else into the
/// store; a valuable only into the store (question B 8). The shipment keeps
/// its state; `event` is the carrier's station there (`parcel.delivered`
/// with `pickup_point` or `back_to_counter` is not used: the shipment is
/// delivered only when the recipient takes it). On `Err` nothing changes
/// and the shipment stays with the carrier (B-59, B-63).
#[allow(dead_code)] // called by track C for valuables and pickup points
pub(crate) fn put_for_pickup(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    parcel_id: ParcelId,
    id: SiteId,
    recipient: CitizenId,
    event: Event,
) -> Result<Place, NoRoom> {
    let Some(s) = site::site(g, id) else {
        return Err(NoRoom::NotHere);
    };
    let (firm, lockers) = (s.firm, s.contents.lockers);
    let Some(p) = g.state.chain.parcel.get(parcel_id) else {
        return Err(NoRoom::NotHere);
    };
    if p.carrier != firm {
        return Err(NoRoom::NotHere);
    }
    let (tier, state) = (p.tier.clone(), p.state);
    let valuable = p.add_ons.iter().any(|a| a.as_str() == VALUABLE);
    let compartment = if valuable || lockers == 0 {
        None
    } else {
        free_compartment(g, id, &tier, lockers)
    };
    let at = match &compartment {
        Some(_) => locker_place(id),
        None if fits_store(g, id, &tier) => Place::Store(id),
        None => return Err(NoRoom::Full),
    };
    parcel::move_parcel(g, out, cause, parcel_id, at, firm, state, event)
        .map_err(|_| NoRoom::NotHere)?;
    let tick = g.state.tick;
    let c = &mut g.state.chain.counter;
    match compartment {
        Some(t) => c.lockers.entry(id).or_default().push((parcel_id, t)),
        None => c.stores.entry(id).or_default().push(parcel_id),
    }
    c.pickups.insert(
        parcel_id,
        Pickup {
            site: id,
            recipient,
            since: tick,
        },
    );
    Ok(at)
}

/// Put a shipment of the carrier back into the store of site `id` (a tour
/// brings back what it could not deliver). The shipment keeps its state;
/// `event` is the carrier's station. On `Err` nothing changes and the
/// shipment stays with the carrier.
#[allow(dead_code)] // called by track C when a tour ends
pub(crate) fn put_back(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    parcel_id: ParcelId,
    id: SiteId,
    event: Event,
) -> Result<(), NoRoom> {
    let firm = site::site(g, id).ok_or(NoRoom::NotHere)?.firm;
    let p = g.state.chain.parcel.get(parcel_id).ok_or(NoRoom::NotHere)?;
    if p.carrier != firm {
        return Err(NoRoom::NotHere);
    }
    let (tier, state) = (p.tier.clone(), p.state);
    if !fits_store(g, id, &tier) {
        return Err(NoRoom::Full);
    }
    parcel::move_parcel(g, out, cause, parcel_id, Place::Store(id), firm, state, event)
        .map_err(|_| NoRoom::NotHere)?;
    g.state.chain.counter.stores.entry(id).or_default().push(parcel_id);
    Ok(())
}

/// Shipments waiting for `citizen` at site `id`.
pub fn pickups_for(g: &Game, citizen: CitizenId, id: SiteId) -> Vec<ParcelId> {
    g.state
        .chain
        .counter
        .pickups
        .iter()
        .filter(|(_, w)| w.site == id && w.recipient == citizen)
        .map(|(p, _)| *p)
        .collect()
}

/// The recipient takes what waits for them in the locker of a site, at
/// any hour (B-56, B-58). Those in the store need the counter (`arrive`).
/// Returns the shipments handed over.
pub fn collect(g: &mut Game, out: &mut Out, cause: Cause, citizen: CitizenId, id: SiteId) -> Vec<ParcelId> {
    let in_locker: Vec<ParcelId> = pickups_for(g, citizen, id)
        .into_iter()
        .filter(|p| {
            g.state
                .chain
                .parcel
                .get(*p)
                .is_some_and(|x| x.at == locker_place(id))
        })
        .collect();
    for &p in &in_locker {
        hand_over(g, out, cause.clone(), citizen, p);
    }
    in_locker
}

/// Hand a waiting shipment to its recipient: `parcel.delivered` with kind
/// `pickup_point`, out of the store or locker. No postage, no commission.
fn hand_over(g: &mut Game, out: &mut Out, cause: Cause, citizen: CitizenId, p: ParcelId) {
    let Some(w) = g.state.chain.counter.pickups.get(&p).cloned() else {
        return;
    };
    let Some(carrier) = g.state.chain.parcel.get(p).map(|x| x.carrier) else {
        return;
    };
    let to = Place::Citizen(citizen);
    let event = Event::ParcelDelivered {
        parcel: p,
        at: to,
        carrier,
        kind: protocol::chain::DeliveryKind::PickupPoint,
    };
    if parcel::move_parcel(g, out, cause, p, to, carrier, ParcelStatus::Delivered, event).is_ok() {
        remove_from_site(g, w.site, p);
        g.state.chain.counter.pickups.remove(&p);
    }
}

fn remove_from_site(g: &mut Game, id: SiteId, p: ParcelId) {
    let c = &mut g.state.chain.counter;
    if let Some(v) = c.stores.get_mut(&id) {
        v.retain(|x| *x != p);
        if v.is_empty() {
            c.stores.remove(&id);
        }
    }
    if let Some(v) = c.lockers.get_mut(&id) {
        v.retain(|(x, _)| *x != p);
        if v.is_empty() {
            c.lockers.remove(&id);
        }
    }
}

/// Shipments not picked up within `pickup_days` go back to the sender
/// (question B 9): `parcel.returned`, still in the store or locker until a
/// tour takes them (`take`).
fn expire_pickups(g: &mut Game, tick: Tick, day_event: EventId, out: &mut Out) {
    let days = u64::from(rules(g).pickup_days);
    let limit = days * g.rules.clock.minutes_to_ticks(1440);
    expire_older(g, tick, limit, day_event, out);
}

fn expire_older(g: &mut Game, tick: Tick, limit: u64, day_event: EventId, out: &mut Out) {
    let due: Vec<ParcelId> = g
        .state
        .chain
        .counter
        .pickups
        .iter()
        .filter(|(_, w)| tick.0 >= w.since.0 + limit)
        .map(|(p, _)| *p)
        .collect();
    for p in due {
        g.state.chain.counter.pickups.remove(&p);
        let Some(x) = g.state.chain.parcel.get(p) else {
            continue;
        };
        let (at, carrier) = (x.at, x.carrier);
        let event = Event::ParcelReturned { parcel: p, at, carrier };
        // a shipment in a state that cannot go back stays where it is
        let _ = parcel::move_parcel(
            g,
            out,
            Cause::Event { id: day_event },
            p,
            at,
            carrier,
            ParcelStatus::Returned,
            event,
        );
    }
}

// ----- tick -----

/// Every tick: services that end are accepted, who waited too long
/// leaves, free counters call the next customer. Only sites with customers.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    if g.state.chain.counter.queues.is_empty() {
        return;
    }
    let sites: Vec<SiteId> = g.state.chain.counter.queues.keys().copied().collect();
    let patience = g
        .rules
        .clock
        .minutes_to_ticks(u64::from(rules(g).queue_patience_minutes));
    for id in sites {
        if site::site(g, id).is_none() {
            // the site is gone: everybody leaves with what they carry
            if let Some(q) = g.state.chain.counter.queues.remove(&id) {
                for v in q.waiting.into_iter().chain(q.serving.into_iter().map(|(v, _)| v)) {
                    let cause = Cause::Rule {
                        rule: "site.closed".into(),
                    };
                    away(g, out, cause, v.citizen, id, v.parcels, Why::Closed);
                }
            }
            continue;
        }
        finish_services(g, id, tick, out);
        leave_impatient(g, id, tick, patience, out);
        call_next(g, id, tick);
        if g.state.chain.counter.queues.get(&id).is_some_and(|q| q.waiting.is_empty() && q.serving.is_empty()) {
            g.state.chain.counter.queues.remove(&id);
        }
    }
}

fn finish_services(g: &mut Game, id: SiteId, tick: Tick, out: &mut Out) {
    let done: Vec<Visit> = {
        let Some(q) = g.state.chain.counter.queues.get_mut(&id) else {
            return;
        };
        let (done, busy): (Vec<_>, Vec<_>) = q.serving.drain(..).partition(|(_, end)| *end <= tick);
        q.serving = busy;
        done.into_iter().map(|(v, _)| v).collect()
    };
    for v in done {
        for p in v.parcels {
            let cause = Cause::Rule {
                rule: "counter.served".into(),
            };
            if g.state.chain.counter.pickups.contains_key(&p) {
                hand_over(g, out, cause, v.citizen, p);
                continue;
            }
            if let Err(w) = accept_at_counter(g, out, cause.clone(), v.citizen, id, p) {
                away(g, out, cause, v.citizen, id, vec![p], w);
            }
        }
    }
}

/// Accept one shipment at the end of its service: store room, postage,
/// commission of the operator at a rented counter (B-13, B-34, B-39).
fn accept_at_counter(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    citizen: CitizenId,
    id: SiteId,
    p: ParcelId,
) -> Result<(), Why> {
    let s = site::site(g, id).expect("site");
    let (firm, ground) = (s.firm, s.ground);
    let Some(parcel) = g.state.chain.parcel.get(p) else {
        return Err(Why::Closed);
    };
    if parcel.state != ParcelStatus::Created || parcel.at != Place::Citizen(citizen) {
        // handed in elsewhere meanwhile: nothing to do (B-87)
        return Ok(());
    }
    let tier = parcel.tier.clone();
    if !fits_store(g, id, &tier) {
        return Err(Why::Refused(AcceptRefusal::StoreFull));
    }
    let accepted = parcel::next_event_id(g, out);
    match parcel::accept(g, out, cause, p, id, Place::Store(id)) {
        Ok(_) => {
            g.state.chain.counter.stores.entry(id).or_default().push(p);
            if let Ground::RentedCounter { building } = ground {
                let fee = Cents(rules(g).counter_commission_cents);
                if fee > Cents::ZERO {
                    let to = site::operator(g, building);
                    g.book(
                        Account::Firm(firm),
                        to,
                        fee,
                        MoneyReason::Commission,
                        Cause::Event { id: accepted },
                        out,
                    );
                }
            }
            Ok(())
        }
        Err(ParcelError::CannotPay { .. }) => Err(Why::CannotPay),
        Err(_) => Err(Why::Closed),
    }
}

fn leave_impatient(g: &mut Game, id: SiteId, tick: Tick, patience: u64, out: &mut Out) {
    let gone: Vec<Visit> = {
        let Some(q) = g.state.chain.counter.queues.get_mut(&id) else {
            return;
        };
        let (gone, stay): (VecDeque<Visit>, VecDeque<Visit>) = q
            .waiting
            .drain(..)
            .partition(|v| tick.0 > v.arrived.0 + patience);
        q.waiting = stay;
        gone.into_iter().collect()
    };
    // the loss of loyalty (`loyalty.changed`, reason queue_left) is booked
    // through track C's `change_loyalty` once it is in main
    for v in gone {
        let left = parcel::next_event_id(g, out);
        out.push((
            Cause::Rule {
                rule: "counter.patience".into(),
            },
            Event::CounterQueueLeft {
                site: id,
                citizen: v.citizen,
            },
        ));
        away(g, out, Cause::Event { id: left }, v.citizen, id, v.parcels, Why::Patience);
    }
}

/// Free counters call the next customers. After closing time those already
/// waiting are still served (question B 6).
fn call_next(g: &mut Game, id: SiteId, tick: Tick) {
    let counters = site::site(g, id).map_or(0, |s| s.contents.counters);
    let staffed = if site::is_open(g, id, tick) {
        staff::staffed_now(g, id, tick)
    } else {
        // after hours the last staff stay until the queue is empty
        counters.min(staff_held(g, id))
    };
    loop {
        let Some(q) = g.state.chain.counter.queues.get(&id) else {
            return;
        };
        if q.serving.len() >= usize::from(staffed) || q.waiting.is_empty() {
            return;
        }
        let v = g
            .state
            .chain
            .counter
            .queues
            .get_mut(&id)
            .and_then(|q| q.waiting.pop_front())
            .expect("waiting");
        let end = Tick(tick.0 + service_ticks(g, &v.parcels));
        g.state
            .chain
            .counter
            .queues
            .get_mut(&id)
            .expect("queue")
            .serving
            .push((v, end));
    }
}

/// Posts of a site that someone holds (a rented counter: always staffed).
fn staff_held(g: &Game, id: SiteId) -> u16 {
    staff::post_rows(g, id)
        .iter()
        .filter(|r| r.citizen.is_some())
        .count()
        .min(usize::from(u16::MAX)) as u16
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(g: &mut Game, tick: Tick, day_event: EventId, out: &mut Out) {
    if !g.state.chain.counter.pickups.is_empty() {
        expire_pickups(g, tick, day_event, out);
    }
}

/// Self-checks of this track: the store holds no more cells than it has
/// (E-SIM-0014), and every shipment in a store, mailbox or locker is there
/// once and has that place as `at` (E-SIM-0012).
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let c = &g.state.chain.counter;
    for (&id, list) in &c.stores {
        let cap = site::site(g, id).map_or(0, |s| s.contents.store_cells);
        let used = store_used(g, id);
        if used > cap {
            g.violation(
                out,
                "E-SIM-0014",
                "capacity.respected",
                format!("store of site {} holds {used} cells of {cap}", id.0),
            );
        }
        check_places(g, out, list.iter().copied(), Place::Store(id));
    }
    for (&id, list) in &c.mailboxes {
        check_places(g, out, list.iter().copied(), mailbox_place(id));
        let room = rules(g).mailbox_letters * u32::from(site::site(g, id).map_or(0, |s| s.contents.mailboxes));
        if list.len() as u32 > room {
            g.violation(out, "E-SIM-0014", "capacity.respected", format!("mailbox of site {} is over", id.0));
        }
    }
    for (&id, list) in &c.lockers {
        check_places(g, out, list.iter().map(|(p, _)| *p), locker_place(id));
    }
    // every shipment whose place is the store of a site is listed there
    for p in g.state.chain.parcel.iter() {
        if let Place::Store(id) = p.at
            && site::site(g, id).is_some()
            && !c.stores.get(&id).is_some_and(|v| v.contains(&p.id))
        {
            g.violation(
                out,
                "E-SIM-0012",
                "parcel.one_place",
                format!("parcel {} is in store {} but not on its list", p.id.0, id.0),
            );
        }
    }
}

fn check_places(
    g: &Game,
    out: &mut Vec<InvariantViolation>,
    list: impl Iterator<Item = ParcelId>,
    place: Place,
) {
    let mut seen = std::collections::BTreeSet::new();
    for p in list {
        let here = g.state.chain.parcel.get(p).is_some_and(|x| x.at == place);
        if !seen.insert(p) || !here {
            g.violation(
                out,
                "E-SIM-0012",
                "parcel.one_place",
                format!("parcel {} is listed at {place:?} but is not there once", p.0),
            );
        }
    }
}

// Events of this track: `parcel.accepted`, `parcel.accept.rejected`.

/// Test states of track B for counters (`testkit`).
#[cfg(feature = "testkit")]
pub mod testkit {
    use super::*;
    use protocol::chain::{Label, Occasion, Party, PartyKind};
    use protocol::{AddOnId, BuildingId, ParcelTierId};

    /// A shipment of `citizen` with service `firm`, in state `created` and
    /// with the citizen, addressed to the citizen's own home.
    pub fn parcel(g: &mut Game, citizen: CitizenId, firm: FirmId, tier: &str, add_ons: &[&str]) -> ParcelId {
        make(g, citizen, None, firm, tier, add_ons)
    }

    /// A shipment from `sender` to `recipient` (for pickups).
    pub fn parcel_to(g: &mut Game, sender: CitizenId, recipient: CitizenId, firm: FirmId, tier: &str, add_ons: &[&str]) -> ParcelId {
        make(g, sender, Some(recipient), firm, tier, add_ons)
    }

    fn make(g: &mut Game, citizen: CitizenId, to: Option<CitizenId>, firm: FirmId, tier: &str, add_ons: &[&str]) -> ParcelId {
        let party = |g: &Game, kind, c: CitizenId| {
            let home = BuildingId(g.state.citizens.home[c.index()]);
            Party {
                kind,
                address: home,
                post_code: super::super::demand::post_code(g, home),
            }
        };
        let sender = party(g, PartyKind::Citizen(citizen), citizen);
        let recipient = match to {
            Some(r) => party(g, PartyKind::Citizen(r), r),
            None => party(g, PartyKind::Business, citizen),
        };
        let mut out = Vec::new();
        parcel::create(
            g,
            &mut out,
            Cause::WorldGen,
            parcel::NewParcel {
                tier: ParcelTierId::new(tier).expect("tier id"),
                add_ons: add_ons.iter().map(|a| AddOnId::new(*a).expect("add-on id")).collect(),
                sender,
                recipient,
                cause: Occasion::Gift,
                label: Label::Printed,
                service: firm,
                at: Place::Citizen(citizen),
            },
        )
    }

    /// The citizen reaches the counter of a site (until track 0's arrival
    /// hook calls `arrive` from the day plan).
    pub fn arrive(g: &mut Game, citizen: CitizenId, site: SiteId, parcels: &[ParcelId]) -> Arrival {
        let mut out = Vec::new();
        super::arrive(g, &mut out, citizen, site, parcels)
    }

    /// Track 0's arrival hook for one citizen at one building; the events
    /// come back.
    pub fn citizen_arrived(g: &mut Game, citizen: CitizenId, at: BuildingId) -> Vec<Event> {
        let mut out = Vec::new();
        super::citizen_arrived(g, citizen, at, &mut out);
        out.into_iter().map(|(_, e)| e).collect()
    }

    /// Drop a shipment into the mailbox or locker; the events come back.
    pub fn drop_in(g: &mut Game, citizen: CitizenId, site: SiteId, p: ParcelId) -> (Result<(), Why>, Vec<Event>) {
        let mut out = Vec::new();
        let r = super::drop_in(g, &mut out, Cause::WorldGen, citizen, site, p);
        (r, out.into_iter().map(|(_, e)| e).collect())
    }

    /// Accept a shipment and put it on a tour of its service, as track C
    /// would before it brings it to a pickup point.
    pub fn out_for_delivery(g: &mut Game, p: ParcelId, driver: CitizenId) {
        let mut out = Vec::new();
        let service = g.state.chain.parcel.get(p).expect("parcel").service;
        parcel::accept(g, &mut out, Cause::WorldGen, p, SiteId(u32::MAX), Place::Store(SiteId(u32::MAX)))
            .expect("accepted");
        parcel::move_parcel(
            g,
            &mut out,
            Cause::WorldGen,
            p,
            Place::Citizen(driver),
            service,
            ParcelStatus::OutForDelivery,
            Event::TourStarted {
                tour: protocol::TourId(0),
                vehicle: protocol::VehicleId(0),
                driver,
            },
        )
        .expect("on tour");
    }

    /// Track C puts a shipment at a site for its recipient.
    pub fn put_for_pickup(g: &mut Game, p: ParcelId, site: SiteId, recipient: CitizenId) -> Result<Place, NoRoom> {
        let mut out = Vec::new();
        let carrier = g.state.chain.parcel.get(p).expect("parcel").carrier;
        let at = g.state.chain.parcel.get(p).expect("parcel").at;
        let event = Event::ParcelReturned { parcel: p, at, carrier };
        super::put_for_pickup(g, &mut out, Cause::WorldGen, p, site, recipient, event)
    }

    /// Track C brings a shipment back into the store.
    pub fn put_back(g: &mut Game, p: ParcelId, site: SiteId) -> Result<(), NoRoom> {
        let mut out = Vec::new();
        let x = g.state.chain.parcel.get(p).expect("parcel");
        let event = Event::ParcelReturned { parcel: p, at: Place::Store(site), carrier: x.carrier };
        super::put_back(g, &mut out, Cause::WorldGen, p, site, event)
    }

    /// The recipient takes what waits in the locker.
    pub fn collect(g: &mut Game, citizen: CitizenId, site: SiteId) -> Vec<ParcelId> {
        let mut out = Vec::new();
        super::collect(g, &mut out, Cause::WorldGen, citizen, site)
    }

    /// Track C takes shipments out for a tour of `carrier`.
    pub fn take(g: &mut Game, site: SiteId, parcels: &[ParcelId], driver: CitizenId) -> Vec<ParcelId> {
        let mut out = Vec::new();
        let carrier = site::site(g, site).expect("site").firm;
        super::take(
            g,
            &mut out,
            &Cause::WorldGen,
            site,
            parcels,
            Place::Citizen(driver),
            carrier,
            |p| Event::ParcelCollected {
                parcel: p,
                at: Place::Citizen(driver),
                carrier,
                tour: protocol::TourId(0),
            },
        )
    }

    /// Set a citizen's money through a booking (to or from the mint), so
    /// the money supply stays whole.
    pub fn with_wealth(g: &mut Game, citizen: CitizenId, cents: i64) {
        let have = g.state.citizens.wealth_cents[citizen.index()];
        let mut out = Vec::new();
        let (from, to, amount) = if cents >= have {
            (Account::Mint, Account::Citizen(citizen), cents - have)
        } else {
            (Account::Citizen(citizen), Account::Mint, have - cents)
        };
        g.book(from, to, Cents(amount), MoneyReason::Wage, Cause::WorldGen, &mut out);
    }

    /// Send back every waiting pickup now, as the day start does after
    /// `pickup_days` (instead of running days).
    pub fn expire_pickups_now(g: &mut Game) -> Vec<Event> {
        let mut out = Vec::new();
        let tick = g.state.tick;
        super::expire_older(g, tick, 0, EventId(0), &mut out);
        out.into_iter().map(|(_, e)| e).collect()
    }

    /// Put a shipment into a store without the counter (self-check tests).
    pub fn break_store(g: &mut Game, site: SiteId, p: ParcelId) {
        g.state.chain.counter.stores.entry(site).or_default().push(p);
    }
}
