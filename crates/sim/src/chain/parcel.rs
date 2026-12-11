//! Track A (Spur A), section S1: shipment, occasion, `parcel.trace`, self-checks of the shipment.
//!
//! Owned by track A. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! # Interface for the other tracks
//!
//! The shipments live in [`ParcelState`]. Its fields are private: other
//! modules read a shipment with [`ParcelState::get`] or [`ParcelState::iter`]
//! and change it only through the functions of this file, which write the
//! place, the carrier, the state, the trace and the event together:
//!
//! - [`move_parcel`]: move a shipment to another place (and carrier, and
//!   state), with a new station in its trace and the event of that station.
//! - [`accept`]: the state change `created` to `accepted` at an acceptance
//!   point, with the postage booked from the sender to the service.
//! - [`postage`]: the postage a firm charges for a shipment (the same number
//!   the choice of the service uses and `accept` books).
//!
//! Shipments are created only in `demand.rs` through [`create`] (guard test
//! `shipments_are_created_only_by_track_a`).

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{
    ChainStatsView, CitizenParcelsView, Occasion, Parcel, ParcelListView, ParcelStatus,
    ParcelTraceView, Party, Place, Station,
};
use protocol::{
    Account, AddOnId, Cause, Cents, Event, EventId, FirmId, MoneyReason, ParcelId, ParcelTierId,
    PriceTierId, ServiceRef, SiteId, Tick,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `ParcelState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// State of track A. Part of the save game and the checksum.
///
/// Fields are private: only this module changes a shipment (A-58).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParcelState {
    /// Every shipment that exists, by id.
    parcels: BTreeMap<ParcelId, Parcel>,
    /// Next id; ids are never reused.
    next_id: u64,
    /// Shipments created since the start of the game.
    created: u64,
    /// Shipments removed from the state since the start (after their
    /// keeping time in an end state).
    removed: u64,
}

impl ParcelState {
    /// A shipment by id.
    pub fn get(&self, id: ParcelId) -> Option<&Parcel> {
        self.parcels.get(&id)
    }

    /// All shipments in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Parcel> {
        self.parcels.values()
    }

    /// Shipments at one place, in id order.
    pub fn at(&self, place: Place) -> impl Iterator<Item = &Parcel> {
        self.parcels.values().filter(move |p| p.at == place)
    }

    /// Number of shipments in the state.
    pub fn len(&self) -> usize {
        self.parcels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parcels.is_empty()
    }

    /// Shipments created since the start of the game.
    pub fn created_total(&self) -> u64 {
        self.created
    }
}

/// Why a shipment could not be moved or accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParcelError {
    /// There is no shipment with this id.
    Unknown(ParcelId),
    /// The state change is not allowed (`allowed`).
    Transition {
        from: ParcelStatus,
        to: ParcelStatus,
    },
    /// The event does not lead into the new state (`STATE_EVENTS`).
    WrongEvent { to: ParcelStatus, event: &'static str },
    /// The payer cannot pay the postage; nothing was booked.
    CannotPay { payer: Account, postage: Cents },
}

/// Allowed state changes (table "Die Sendung", decision of track A):
/// `created` → `accepted` → `in_transit` → `at_customs` / `out_for_delivery`
/// / `lost`; `at_customs` → `in_transit` / `seized`; `out_for_delivery` →
/// `delivered` / `returned` / `in_transit` / `lost`; `returned` →
/// `delivered` / `lost`. `delivered`, `lost` and `seized` are end states.
/// Staying in the same state (a move inside the chain) is always allowed
/// except in an end state.
pub fn allowed(from: ParcelStatus, to: ParcelStatus) -> bool {
    use ParcelStatus::*;
    if is_end(from) {
        return false;
    }
    if from == to {
        return true;
    }
    matches!(
        (from, to),
        (Created, Accepted)
            | (Accepted, InTransit)
            | (Accepted, OutForDelivery)
            | (Accepted, Lost)
            | (InTransit, AtCustoms)
            | (InTransit, OutForDelivery)
            | (InTransit, Lost)
            | (AtCustoms, InTransit)
            | (AtCustoms, Seized)
            | (OutForDelivery, Delivered)
            | (OutForDelivery, Returned)
            | (OutForDelivery, InTransit)
            | (OutForDelivery, Lost)
            | (Returned, Delivered)
            | (Returned, Lost)
    )
}

/// `delivered`, `lost` and `seized` end a shipment.
pub fn is_end(state: ParcelStatus) -> bool {
    matches!(
        state,
        ParcelStatus::Delivered | ParcelStatus::Lost | ParcelStatus::Seized
    )
}

/// Id the next event pushed to `out` will get: the game numbers the events
/// of the chain in the order of `out` (`Game::emit_chain`). Use it as
/// `Cause::Event` for a follow-up in the same step or command.
pub fn next_event_id(g: &Game, out: &Out) -> EventId {
    EventId(g.state.next_event_id + out.len() as u64)
}

/// Move a shipment: new place, carrier and state, one new station with
/// `cause`, and `event` (the event of the station, named by its owner) in
/// `out`. Checks the state change (`allowed`) and that `event` leads into
/// a new state (`protocol::chain::STATE_EVENTS`); on error nothing changes.
#[allow(clippy::too_many_arguments)] // the shape the other tracks agreed on
pub fn move_parcel(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    parcel: ParcelId,
    to: Place,
    carrier: FirmId,
    state: ParcelStatus,
    event: Event,
) -> Result<(), ParcelError> {
    move_parcels(g, out, cause, &[parcel], to, carrier, state, event)
}

/// Move several shipments together (a tour starts, a container is loaded):
/// one station each with `cause`, and `event` once in `out`. All or
/// nothing: if one shipment cannot move, none moves and no event is
/// reported.
#[allow(clippy::too_many_arguments)] // the shape the other tracks agreed on
pub fn move_parcels(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    parcels: &[ParcelId],
    to: Place,
    carrier: FirmId,
    state: ParcelStatus,
    event: Event,
) -> Result<(), ParcelError> {
    let s = &mut g.state.chain.parcel;
    for id in parcels {
        let p = s.parcels.get(id).ok_or(ParcelError::Unknown(*id))?;
        check_change(p.state, state, &event)?;
    }
    let tick = g.state.tick;
    for id in parcels {
        let p = s.parcels.get_mut(id).expect("checked above");
        p.at = to;
        p.carrier = carrier;
        p.state = state;
        p.trace.push(Station {
            tick,
            at: to,
            carrier,
            cause: cause.clone(),
        });
    }
    out.push((cause, event));
    Ok(())
}

/// Change the condition of the goods (rain, rough handling): place,
/// carrier and state stay, one new station with `cause` and `event` (for
/// example `parcel.damaged`) in `out`. Not in an end state.
pub fn set_condition(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    parcel: ParcelId,
    condition: protocol::chain::Condition,
    event: Event,
) -> Result<(), ParcelError> {
    let p = g
        .state
        .chain
        .parcel
        .get(parcel)
        .ok_or(ParcelError::Unknown(parcel))?;
    let (at, carrier, state) = (p.at, p.carrier, p.state);
    move_parcel(g, out, cause, parcel, at, carrier, state, event)?;
    let p = g.state.chain.parcel.parcels.get_mut(&parcel).expect("moved above");
    p.condition = condition;
    Ok(())
}

/// Hand a shipment to another carrier where it is, without changing its
/// place or state: one new station with `cause` and `event` (for example
/// `handover.done`) in `out`. Same rules as [`move_parcel`].
pub fn set_carrier(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    parcel: ParcelId,
    carrier: FirmId,
    event: Event,
) -> Result<(), ParcelError> {
    let p = g
        .state
        .chain
        .parcel
        .get(parcel)
        .ok_or(ParcelError::Unknown(parcel))?;
    let (at, state) = (p.at, p.state);
    move_parcel(g, out, cause, parcel, at, carrier, state, event)
}

fn check_change(from: ParcelStatus, to: ParcelStatus, event: &Event) -> Result<(), ParcelError> {
    if !allowed(from, to) {
        return Err(ParcelError::Transition { from, to });
    }
    if from != to {
        let name = event.name();
        let leads = protocol::chain::STATE_EVENTS
            .iter()
            .any(|(s, names)| *s == to && names.contains(&name));
        if !leads {
            return Err(ParcelError::WrongEvent { to, event: name });
        }
    }
    Ok(())
}

/// Price tier a firm set for a service, or the default tier.
fn tier_of<'a>(g: &'a Game, firm: FirmId, service: &ServiceRef) -> &'a PriceTierId {
    g.state
        .firms
        .get(firm.index())
        .and_then(|f| f.prices.get(service))
        .unwrap_or(&g.content.balance.prices.default_tier)
}

fn factor(g: &Game, tier: &PriceTierId) -> i64 {
    g.content
        .balance
        .prices
        .tier_factor_permille
        .iter()
        .find(|(t, _)| t == tier)
        .map_or(1000, |(_, f)| i64::from(*f))
}

/// Postage `firm` charges for a shipment of `tier` with `add_ons`: base
/// price of the tier times the factor of the firm's price tier, plus each
/// add-on's surcharge times its factor, in whole cents, each part rounded
/// down (`balance/prices.ron`).
pub fn postage(g: &Game, firm: FirmId, tier: &ParcelTierId, add_ons: &[AddOnId]) -> Cents {
    let b = &g.content.balance.prices;
    let base = b
        .base_price_cents
        .iter()
        .find(|(t, _)| t == tier)
        .map_or(0, |(_, c)| *c);
    let mut sum = base * factor(g, tier_of(g, firm, &ServiceRef::Parcel(tier.clone()))) / 1000;
    for a in add_ons {
        let s = b
            .addon_surcharge_cents
            .iter()
            .find(|(t, _)| t == a)
            .map_or(0, |(_, c)| *c);
        sum += s * factor(g, tier_of(g, firm, &ServiceRef::AddOn(a.clone()))) / 1000;
    }
    Cents(sum)
}

/// Account that pays the postage of a shipment: the citizen for their own
/// shipments; for a return the merchant (Keith, 10.12.2026, question 7);
/// for businesses and authorities the account of the sender building.
pub fn payer(g: &Game, p: &Parcel) -> Account {
    match (p.cause, p.sender.kind) {
        (Occasion::Return { original }, _) => g
            .state
            .chain
            .parcel
            .get(original)
            .map_or_else(|| super::demand::business_account(g, p.recipient.address), |o| {
                super::demand::business_account(g, o.sender.address)
            }),
        (_, protocol::chain::PartyKind::Citizen(c)) => Account::Citizen(c),
        (_, protocol::chain::PartyKind::Business) => {
            super::demand::business_account(g, p.sender.address)
        }
        (_, protocol::chain::PartyKind::Authority) => {
            super::demand::authority_account(g, p.sender.address)
        }
    }
}

/// Money an account can spend; `None` for accounts that may go below zero.
pub(crate) fn spendable(g: &Game, account: &Account) -> Option<Cents> {
    match account {
        Account::Citizen(c) => Some(Cents(
            g.state.citizens.wealth_cents.get(c.index()).copied().unwrap_or(0),
        )),
        // businesses may go negative until the economy is simulated
        Account::Firm(_) | Account::Mint | Account::Business(_) => None,
        other => Some(g.state.ledger.balance(other)),
    }
}

/// State change `created` → `accepted` at an acceptance point of `site`:
/// the shipment goes to `at` with carrier `service`, `parcel.accepted` is
/// reported with `cause`, and the postage is booked once from the payer to
/// the service with `Cause::Event` on `parcel.accepted` (A-44). Returns the
/// postage. When the payer cannot pay, or the change is not allowed,
/// nothing changes.
pub fn accept(
    g: &mut Game,
    out: &mut Out,
    cause: Cause,
    parcel: ParcelId,
    site: SiteId,
    at: Place,
) -> Result<Cents, ParcelError> {
    let p = g
        .state
        .chain
        .parcel
        .get(parcel)
        .ok_or(ParcelError::Unknown(parcel))?;
    if !allowed(p.state, ParcelStatus::Accepted) || p.state == ParcelStatus::Accepted {
        return Err(ParcelError::Transition {
            from: p.state,
            to: ParcelStatus::Accepted,
        });
    }
    let service = p.service;
    let amount = postage(g, service, &p.tier, &p.add_ons);
    let from = payer(g, p);
    if spendable(g, &from).is_some_and(|have| have < amount) {
        return Err(ParcelError::CannotPay {
            payer: from,
            postage: amount,
        });
    }
    let accepted = next_event_id(g, out);
    move_parcel(
        g,
        out,
        cause,
        parcel,
        at,
        service,
        ParcelStatus::Accepted,
        Event::ParcelAccepted {
            parcel,
            at,
            carrier: service,
            site,
        },
    )?;
    if amount > Cents::ZERO {
        g.book(
            from,
            Account::Firm(service),
            amount,
            MoneyReason::Postage,
            Cause::Event { id: accepted },
            out,
        );
    }
    if let Some(f) = g.state.firms.get_mut(service.index()) {
        f.stats.in_transit += 1;
    }
    Ok(amount)
}

/// What `demand.rs` gives to create a shipment.
pub(crate) struct NewParcel {
    pub tier: ParcelTierId,
    pub add_ons: Vec<AddOnId>,
    pub sender: Party,
    pub recipient: Party,
    pub cause: Occasion,
    pub label: protocol::chain::Label,
    pub service: FirmId,
    /// Where the shipment is when it is created (the sender).
    pub at: Place,
}

/// Create a shipment in state `created` with its first station and
/// `parcel.created` (`cause` is the rule of the occasion). Only
/// `demand.rs` calls this. Returns the new id.
pub(crate) fn create(g: &mut Game, out: &mut Out, cause: Cause, n: NewParcel) -> ParcelId {
    let tick = g.state.tick;
    let s = &mut g.state.chain.parcel;
    let id = ParcelId(s.next_id);
    s.next_id += 1;
    s.created += 1;
    let carrier = n.service;
    let parcel = Parcel {
        id,
        tier: n.tier.clone(),
        add_ons: n.add_ons.clone(),
        sender: n.sender,
        recipient: n.recipient,
        cause: n.cause,
        label: n.label,
        service: n.service,
        carrier,
        at: n.at,
        route: protocol::chain::Route::default(),
        condition: protocol::chain::Condition::Intact,
        trace: vec![Station {
            tick,
            at: n.at,
            carrier,
            cause: cause.clone(),
        }],
        state: ParcelStatus::Created,
    };
    s.parcels.insert(id, parcel);
    out.push((
        cause,
        Event::ParcelCreated {
            parcel: id,
            at: n.at,
            carrier,
            tier: n.tier,
            add_ons: n.add_ons,
            sender: n.sender,
            recipient: n.recipient,
            cause: n.cause,
            label: n.label,
            service: n.service,
        },
    ));
    id
}

/// Drop finished shipments (`delivered`, `lost`, `seized`) whose last
/// station is older than `keep_days` (Keith, 10.12.2026, question 10).
pub(crate) fn forget_finished(g: &mut Game, now: Tick) {
    let keep = u64::from(g.content.chain.demand.keep_days) * g.rules.clock.ticks_per_day;
    let Some(limit) = now.0.checked_sub(keep) else {
        return;
    };
    let s = &mut g.state.chain.parcel;
    let before = s.parcels.len();
    s.parcels.retain(|_, p| {
        !(is_end(p.state) && p.trace.last().is_some_and(|st| st.tick.0 < limit))
    });
    s.removed += (before - s.parcels.len()) as u64;
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

fn violation(g: &Game, out: &mut Vec<InvariantViolation>, code: &'static str, rule: &'static str, message: String) {
    out.push(InvariantViolation {
        code,
        rule,
        tick: g.state.tick.0,
        message,
    });
}

/// Whether a shipment's place fits its state (A-66).
pub fn place_fits(p: &Parcel) -> bool {
    use ParcelStatus::*;
    match p.state {
        Created => match p.sender.kind {
            protocol::chain::PartyKind::Citizen(c) => p.at == Place::Citizen(c),
            _ => p.at == Place::Doorstep(p.sender.address),
        },
        Delivered => match p.at {
            Place::Citizen(c) => p.recipient.kind == protocol::chain::PartyKind::Citizen(c),
            Place::Doorstep(b) | Place::HouseMailbox(b) => b == p.recipient.address,
            Place::Part { .. } | Place::Store(_) => true,
            _ => false,
        },
        Lost => true,
        _ => p.at != Place::Thief,
    }
}

/// Self-checks of this track (codes in `crate::invariants::RULES`):
/// `parcel.one_place` (place fits state, sender and recipient differ, last
/// station is the place and the carrier) and `parcel.no_silent_change`
/// (created = removed + held).
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let s = &g.state.chain.parcel;
    for p in s.parcels.values() {
        let last_ok = p
            .trace
            .last()
            .is_some_and(|st| st.at == p.at && st.carrier == p.carrier);
        if !place_fits(p) || !last_ok || p.sender.address == p.recipient.address && p.sender.kind == p.recipient.kind {
            violation(
                g,
                out,
                "E-SIM-0012",
                "parcel.one_place",
                format!("parcel {} in state {:?} at {:?} does not fit its place or trace", p.id, p.state, p.at),
            );
        }
    }
    if s.created != s.removed + s.parcels.len() as u64 || s.next_id != s.created {
        violation(
            g,
            out,
            "E-SIM-0013",
            "parcel.no_silent_change",
            format!(
                "{} shipments created, {} removed, {} held, next id {}",
                s.created,
                s.removed,
                s.parcels.len(),
                s.next_id
            ),
        );
    }
}

fn not_found(id: u64) -> QueryError {
    QueryError::NotFound { kind: "parcel", id }
}

fn bad(name: &str, message: &str) -> QueryError {
    QueryError::InvalidArgument {
        name: name.into(),
        message: message.into(),
    }
}

/// `query.parcel.trace {parcel}`: the shipment and its stations.
pub(crate) fn query_parcel_trace(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let id = crate::query::arg_u64(args, "parcel")?;
    let p = g.state.chain.parcel.get(ParcelId(id)).ok_or_else(|| not_found(id))?;
    Ok(serde_json::to_value(ParcelTraceView {
        implemented: true,
        stations: p.trace.clone(),
        parcel: Some(p.clone()),
    })
    .expect("views serialize"))
}

fn opt_arg<T: serde::de::DeserializeOwned>(args: &Value, name: &str, what: &str) -> Result<Option<T>, QueryError> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|_| bad(name, what)),
    }
}

/// `query.parcel.list {at?, state?, service?, limit?}`: shipments filtered
/// by place, state and service, at most `limit` (and `list_limit`).
pub(crate) fn query_parcel_list(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let at: Option<Place> = opt_arg(args, "at", "a place")?;
    let state: Option<ParcelStatus> = opt_arg(args, "state", "a shipment state")?;
    let service: Option<FirmId> = opt_arg(args, "service", "a firm id")?;
    let cap = u64::from(g.content.chain.demand.list_limit);
    let limit = opt_arg::<u64>(args, "limit", "a non-negative integer")?.unwrap_or(cap).min(cap) as usize;
    let parcels = g
        .state
        .chain
        .parcel
        .iter()
        .filter(|p| at.is_none_or(|a| p.at == a))
        .filter(|p| state.is_none_or(|s| p.state == s))
        .filter(|p| service.is_none_or(|f| p.service == f))
        .take(limit)
        .map(|p| protocol::chain::ParcelRow {
            parcel: p.id,
            tier: p.tier.clone(),
            state: p.state,
            at: p.at,
            service: p.service,
            carrier: p.carrier,
        })
        .collect();
    Ok(serde_json::to_value(ParcelListView {
        implemented: true,
        at,
        state,
        service,
        parcels,
    })
    .expect("views serialize"))
}

/// `query.citizen.parcels {citizen}`: what a citizen sent and receives.
pub(crate) fn query_citizen_parcels(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let id = crate::query::arg_u64(args, "citizen")?;
    if id as usize >= g.state.citizens.len() {
        return Err(QueryError::NotFound { kind: "citizen", id });
    }
    let c = protocol::chain::PartyKind::Citizen(protocol::CitizenId(id as u32));
    let mut view = CitizenParcelsView {
        implemented: true,
        citizen: Some(protocol::CitizenId(id as u32)),
        ..Default::default()
    };
    for p in g.state.chain.parcel.iter() {
        if p.sender.kind == c {
            view.sent.push(p.id);
        }
        if p.recipient.kind == c {
            view.received.push(p.id);
        }
    }
    Ok(serde_json::to_value(view).expect("views serialize"))
}

/// `query.chain.stats`: per service and sender country: delivered, lost
/// and open shipments, mean ticks from acceptance to delivery.
pub(crate) fn query_chain_stats(g: &Game, _args: &Value) -> Result<Value, QueryError> {
    let mut rows: BTreeMap<(FirmId, protocol::CountryId), (protocol::chain::ChainStatsRow, u64)> =
        BTreeMap::new();
    for p in g.state.chain.parcel.iter() {
        let key = (p.service, p.sender.post_code.country);
        let (row, sum) = rows.entry(key).or_insert_with(|| {
            (
                protocol::chain::ChainStatsRow {
                    firm: key.0,
                    country: key.1,
                    delivered: 0,
                    transit_ticks_avg: 0,
                    backlog: 0,
                    lost: 0,
                    occasions: Vec::new(),
                },
                0,
            )
        });
        match p.state {
            ParcelStatus::Delivered => {
                row.delivered += 1;
                let accepted = p.trace.get(1).map_or(0, |s| s.tick.0);
                *sum += p.trace.last().map_or(0, |s| s.tick.0).saturating_sub(accepted);
            }
            ParcelStatus::Lost | ParcelStatus::Seized => row.lost += 1,
            ParcelStatus::Created => {}
            _ => row.backlog += 1,
        }
    }
    // Occasions count per country (an occasion without a route has no
    // firm): every row of the country carries them, and a country with
    // occasions but no shipment gets a row for firm 0 (A-37).
    let demand = &g.state.chain.demand.counts;
    for country in demand.keys().map(|(c, _)| *c) {
        if !rows.keys().any(|(_, c)| *c == country) {
            rows.insert(
                (FirmId(0), country),
                (
                    protocol::chain::ChainStatsRow {
                        firm: FirmId(0),
                        country,
                        delivered: 0,
                        transit_ticks_avg: 0,
                        backlog: 0,
                        lost: 0,
                        occasions: Vec::new(),
                    },
                    0,
                ),
            );
        }
    }
    let rows = rows
        .into_values()
        .map(|(mut r, sum)| {
            r.transit_ticks_avg = sum / u64::from(r.delivered.max(1));
            r.occasions = demand
                .iter()
                .filter(|((c, _), _)| *c == r.country)
                .map(|((_, kind), n)| protocol::chain::OccasionCounts {
                    occasion: kind.name().to_string(),
                    created: n.created,
                    no_route: n.no_route,
                    no_money: n.no_money,
                })
                .collect();
            r
        })
        .collect();
    Ok(serde_json::to_value(ChainStatsView {
        implemented: true,
        rows,
    })
    .expect("views serialize"))
}

// Events of this track: `parcel.created`, `parcel.lost`.

