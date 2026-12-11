//! Track A (Spur A), section S1: why shipments are sent: orders, contacts, gifts, choice of the service.
//!
//! Owned by track A. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! Every day at the start of the world day each citizen rolls once per
//! occasion (seed, citizen, day, occasion: the result does not depend on
//! the order, A-21). An occasion that happens gets a minute in the local
//! window of `balance/demand.ron` and waits in `DemandState::pending` until
//! that tick. Then the sender chooses a service among those that reach the
//! recipient and the shipment is created (`parcel::create`). An occasion
//! with no service that reaches the recipient, or a citizen who cannot pay
//! even the cheapest one, lapses and is counted (Keith, 10.12.2026,
//! questions 6 and 8).

use super::Out;
use super::parcel::{self, NewParcel};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::rng::roll;
use content::BuildingKind;
use protocol::chain::{Label, Occasion, ParcelStatus, Party, PartyKind, Place, PostCode};
use protocol::{
    Account, AddOnId, BuildingId, Cause, CitizenId, CountryId, EventId, FirmId, ParcelId,
    ParcelTierId, Tick,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `DemandState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// Kinds of occasion this file creates, in roll order. Restock comes with
/// the economy (Keith, 10.12.2026, question 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Gift,
    PrivateMail,
    Order,
    Invoice,
    Notice,
    Return,
}

impl Kind {
    const DAILY: [Kind; 5] = [
        Kind::Gift,
        Kind::PrivateMail,
        Kind::Order,
        Kind::Invoice,
        Kind::Notice,
    ];

    /// Rule name in `Cause::Rule` of `parcel.created`.
    pub fn rule(self) -> &'static str {
        match self {
            Kind::Gift => "demand.gift",
            Kind::PrivateMail => "demand.letter",
            Kind::Order => "demand.order",
            Kind::Invoice | Kind::Notice => "demand.authority",
            Kind::Return => "demand.return",
        }
    }

    /// Name of the occasion (`Occasion::KINDS`), as `chain.stats` shows it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Gift => "gift",
            Kind::PrivateMail => "private_mail",
            Kind::Order => "order",
            Kind::Invoice => "invoice",
            Kind::Notice => "notice",
            Kind::Return => "return",
        }
    }

    fn salt(self) -> u64 {
        0xD3_4A_00 + self as u64
    }
}

/// An occasion waiting for its local minute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    pub kind: Kind,
    /// The citizen the occasion belongs to (sender of gifts and letters,
    /// recipient of orders, invoices and notices; sender of a return).
    pub citizen: CitizenId,
    /// The world day it was rolled on.
    pub day: u64,
    /// The order a return refers to.
    pub original: Option<ParcelId>,
}

/// Counters of one country and occasion kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub created: u32,
    /// No service reaches the recipient.
    pub no_route: u32,
    /// The sender cannot pay even the cheapest service.
    pub no_money: u32,
}

/// State of track A. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandState {
    /// Contacts of citizen `i` are `contacts[start[i]..start[i + 1]]`
    /// (three to six each; 4 bytes per contact, A-32).
    pub contact_start: Vec<u32>,
    pub contacts: Vec<u32>,
    /// Occasions by the tick they happen at, in roll order.
    pub pending: BTreeMap<(Tick, u32), Pending>,
    pub next_pending: u32,
    /// What happened to occasions, per sender country and kind.
    pub counts: BTreeMap<(CountryId, Kind), Counts>,
}

impl DemandState {
    /// Contacts of a citizen.
    pub fn contacts_of(&self, c: CitizenId) -> &[u32] {
        let i = c.index();
        match (self.contact_start.get(i), self.contact_start.get(i + 1)) {
            (Some(&a), Some(&b)) => &self.contacts[a as usize..b as usize],
            _ => &[],
        }
    }
}

// ----- contacts -----

/// Once at world generation, after the citizens exist: contacts.
pub(crate) fn world_generated(g: &mut Game, _out: &mut Out) {
    let lists = make_contacts(g);
    let s = &mut g.state.chain.demand;
    s.contact_start.clear();
    s.contacts.clear();
    for list in lists {
        s.contact_start.push(s.contacts.len() as u32);
        s.contacts.extend(list);
    }
    s.contact_start.push(s.contacts.len() as u32);
}

#[allow(clippy::needless_range_loop)] // columns of `Citizens` by index
fn make_contacts(g: &Game) -> Vec<Vec<u32>> {
    let d = &g.content.chain.demand;
    let cz = &g.state.citizens;
    let n = cz.len();
    let seed = g.state.settings.seed;
    let country_of = |c: usize| g.state.cities[usize::from(cz.city[c])].country;
    let mut by_city: BTreeMap<u16, Vec<u32>> = BTreeMap::new();
    let mut by_country: BTreeMap<CountryId, Vec<u32>> = BTreeMap::new();
    for c in 0..n {
        by_city.entry(cz.city[c]).or_default().push(c as u32);
        by_country.entry(country_of(c)).or_default().push(c as u32);
    }
    let all: Vec<u32> = (0..n as u32).collect();
    (0..n)
        .map(|c| {
            if n < 4 {
                // tiny test worlds: everyone else
                return all.iter().copied().filter(|&o| o as usize != c).collect();
            }
            let span = u64::from(d.contacts_max - d.contacts_min) + 1;
            let want = usize::from(d.contacts_min)
                + crate::rng::roll_below(seed, c as u64, 0xC0_17AC, 0, span) as usize;
            let city = &by_city[&cz.city[c]];
            let country = &by_country[&country_of(c)];
            let mut list = Vec::with_capacity(want);
            let mut attempt = 0u64;
            while list.len() < want && attempt < 64 {
                attempt += 1;
                let r = roll(seed, c as u64, 0xC0_17AD, attempt) % 1000;
                let [p_city, p_country, _] = d.contact_scope_permille;
                let other = if r < u64::from(p_city) {
                    pick(seed, c, attempt, city, |_| true)
                } else if r < u64::from(p_city + p_country) {
                    pick(seed, c, attempt, country, |o| cz.city[o as usize] != cz.city[c])
                } else {
                    pick(seed, c, attempt, &all, |o| country_of(o as usize) != country_of(c))
                }
                .or_else(|| pick(seed, c, attempt, city, |_| true));
                if let Some(o) = other
                    && o as usize != c
                    && !list.contains(&o)
                {
                    list.push(o);
                }
            }
            // a town too small for the rest: fill from anywhere, in order
            for &o in &all {
                if list.len() >= want {
                    break;
                }
                if o as usize != c && !list.contains(&o) {
                    list.push(o);
                }
            }
            list
        })
        .collect()
}

/// One member of `pool` that passes `ok`, by roll; a few tries.
fn pick(seed: u64, c: usize, attempt: u64, pool: &[u32], ok: impl Fn(u32) -> bool) -> Option<u32> {
    if pool.is_empty() {
        return None;
    }
    (0..4u64).find_map(|k| {
        let o = pool[roll(seed, c as u64, 0xC0_17AE + k, attempt) as usize % pool.len()];
        ok(o).then_some(o)
    })
}

/// After a move to another town: former neighbours of the old town stay as
/// contacts there (A-31). `old_neighbours` are citizens of the old town;
/// the list keeps at most `max` entries, newest first.
pub fn contacts_after_move(old: &[u32], old_neighbours: &[u32], me: u32, max: usize) -> Vec<u32> {
    let mut list: Vec<u32> = Vec::with_capacity(max);
    for &o in old_neighbours.iter().chain(old) {
        if list.len() >= max {
            break;
        }
        if o != me && !list.contains(&o) {
            list.push(o);
        }
    }
    list
}

// ----- parties and post codes -----

/// Postal code of a building: country, postal district of its town on the
/// planet, and its street as quarter.
pub fn post_code(g: &Game, building: BuildingId) -> PostCode {
    let b = &g.state.buildings[building.index()];
    let city = b.city.index();
    let country = g.state.cities[city].country;
    let world = &g.land.world;
    let district = g
        .land
        .towns
        .get(city)
        .and_then(|&t| world.cities.get(usize::from(t)))
        .and_then(|t| world.district.get(t.cell as usize))
        .map_or(0, |&d| if d == u8::MAX { 0 } else { u16::from(d) + 1 });
    let quarter = g
        .addresses
        .get(city)
        .and_then(|a| a.plot.get(b.plot as usize))
        .map_or(0, |&(street, _)| street as u16);
    PostCode {
        country,
        district,
        quarter,
    }
}

fn party(g: &Game, kind: PartyKind, building: BuildingId) -> Party {
    Party {
        kind,
        address: building,
        post_code: post_code(g, building),
    }
}

fn citizen_party(g: &Game, c: CitizenId) -> Party {
    party(g, PartyKind::Citizen(c), g.state.citizens.home_id(c.0))
}

/// Account that pays for a business (shop, online trader) at `building`.
pub(crate) fn business_account(_g: &Game, building: BuildingId) -> Account {
    Account::Business(building)
}

/// Account that pays for an authority at `building`: like a business until
/// authorities pay from the treasury of their country.
pub(crate) fn authority_account(_g: &Game, building: BuildingId) -> Account {
    Account::Business(building)
}

// ----- choice of the service -----

/// Firms that can bring a shipment to `to`: the firm's home country or a
/// licence there. Stand-in until the routes of tracks G, H and I answer.
pub(crate) fn reaches(g: &Game, firm: FirmId, to: &Party) -> bool {
    let country = to.post_code.country;
    g.home_country(firm) == country || g.state.licensing.get(firm, country).is_some()
}

/// Reputation of a firm in a country, permille. Start value until track C
/// changes it.
pub(crate) fn reputation(g: &Game, _firm: FirmId, _country: CountryId) -> u32 {
    g.content.chain.demand.reputation_start_permille
}

/// Loyalty of a citizen to a firm, permille. Start value until track C
/// changes it.
pub(crate) fn loyalty(g: &Game, _citizen: CitizenId, _firm: FirmId) -> u32 {
    g.content.chain.demand.loyalty_start_permille
}

/// Detour in metres from the citizen's ways to the nearest acceptance point
/// of the firm (track B, `site::detour_m`). A firm without an acceptance
/// point in the citizen's city scores as infinitely far away: its detour
/// share is about 0, the other three inputs still count.
pub(crate) fn detour_m(g: &Game, citizen: CitizenId, firm: FirmId) -> u32 {
    super::site::detour_m(g, citizen, firm).unwrap_or(u32::MAX)
}

/// The four inputs of the choice for one service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub firm: FirmId,
    pub postage: i64,
    pub reputation: u32,
    pub loyalty: u32,
    pub detour_m: u32,
}

/// Score of each offer in permille: weighted sum of price (cheapest = 1000),
/// reputation, loyalty and detour (`detour_half_m` = 500). Without a
/// citizen (business, authority) only price and reputation count, scaled
/// up to 1000 (question 3).
pub fn scores(d: &content::chain::demand::DemandBalance, offers: &[Offer], citizen: bool) -> Vec<u64> {
    let cheapest = offers.iter().map(|o| o.postage.max(1)).min().unwrap_or(1);
    offers
        .iter()
        .map(|o| {
            let price = 1000 * cheapest as u64 / o.postage.max(1) as u64;
            let detour = 1000 * u64::from(d.detour_half_m)
                / (u64::from(d.detour_half_m) + u64::from(o.detour_m));
            let (wp, wr) = (u64::from(d.weight_price), u64::from(d.weight_reputation));
            if citizen {
                (wp * price
                    + wr * u64::from(o.reputation)
                    + u64::from(d.weight_loyalty) * u64::from(o.loyalty)
                    + u64::from(d.weight_detour) * detour)
                    / 1000
            } else {
                (wp * price + wr * u64::from(o.reputation)) / (wp + wr).max(1)
            }
        })
        .collect()
}

/// Pick one offer by a fixed roll weighted with score^sharpness.
pub fn choose(d: &content::chain::demand::DemandBalance, offers: &[Offer], citizen: bool, r: u64) -> usize {
    let w: Vec<u128> = scores(d, offers, citizen)
        .into_iter()
        .map(|s| u128::from(s.max(1)).pow(d.choice_sharpness))
        .collect();
    let total: u128 = w.iter().sum();
    let mut x = (u128::from(r) * total) >> 64;
    for (i, wi) in w.iter().enumerate() {
        if x < *wi {
            return i;
        }
        x -= wi;
    }
    w.len() - 1
}

// ----- the day -----

/// Every tick: create the shipments whose occasion is due.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    while let Some(entry) = g.state.chain.demand.pending.first_entry() {
        if entry.key().0 > tick {
            break;
        }
        let p = entry.remove();
        happen(g, p, out);
    }
}

/// At the start of each day: roll the occasions of the day, returns of
/// orders delivered yesterday, and drop finished shipments past their
/// keeping time.
#[allow(clippy::needless_range_loop)] // columns of `Citizens` by index
pub(crate) fn start_day(g: &mut Game, tick: Tick, _day_event: EventId, _out: &mut Out) {
    let tpd = g.rules.clock.ticks_per_day;
    let day = tick.0 / tpd.max(1);
    let seed = g.state.settings.seed;
    let d = &g.content.chain.demand;
    let mut new = Vec::new();
    for c in 0..g.state.citizens.len() {
        let class = usize::from(g.state.citizens.class[c]).min(2);
        for kind in Kind::DAILY {
            let rate = match kind {
                Kind::Gift => d.gift_per_1000[class],
                Kind::PrivateMail => d.private_mail_per_1000[class],
                Kind::Order => d.order_per_1000[class],
                Kind::Invoice => d.invoice_per_1000[class],
                Kind::Notice => d.notice_per_1000[class],
                Kind::Return => 0,
            };
            if rate > 0 && roll(seed, c as u64, day, kind.salt()) % 1000 < u64::from(rate) {
                new.push(Pending {
                    kind,
                    citizen: CitizenId(c as u32),
                    day,
                    original: None,
                });
            }
        }
    }
    // returns: once, on the day after the order was delivered (A-53)
    if d.return_permille > 0 && day > 0 {
        for p in g.state.chain.parcel.iter() {
            if let (Occasion::Order { .. }, ParcelStatus::Delivered, PartyKind::Citizen(c)) =
                (p.cause, p.state, p.recipient.kind)
                && p.trace.last().is_some_and(|s| s.tick.0 / tpd == day - 1)
                && roll(seed, p.id.0, day, Kind::Return.salt()) % 1000
                    < u64::from(d.return_permille)
            {
                new.push(Pending {
                    kind: Kind::Return,
                    citizen: c,
                    day,
                    original: Some(p.id),
                });
            }
        }
    }
    for p in new {
        let at = local_tick(g, &p, tick);
        let s = &mut g.state.chain.demand;
        s.pending.insert((at, s.next_pending), p);
        s.next_pending = s.next_pending.wrapping_add(1);
    }
    parcel::forget_finished(g, tick);
}

/// The tick of an occasion: a rolled minute of the local window in the
/// citizen's town, on the local day that is not yet over.
fn local_tick(g: &Game, p: &Pending, now: Tick) -> Tick {
    let d = &g.content.chain.demand;
    let city = usize::from(g.state.citizens.city[p.citizen.index()]);
    let minute = u64::from(d.window_start_minute)
        + roll(
            g.state.settings.seed,
            p.citizen.0.into(),
            p.day,
            p.kind.salt() ^ 0xFF,
        ) % u64::from(d.window_minutes.max(1));
    let local_day = g.local.day(city, now);
    let at = g.local.at(&g.rules.clock, city, local_day, minute);
    if at >= now {
        at
    } else {
        g.local.at(&g.rules.clock, city, local_day + 1, minute)
    }
}

fn count(g: &mut Game, country: CountryId, kind: Kind) -> &mut Counts {
    g.state.chain.demand.counts.entry((country, kind)).or_default()
}

/// The occasion's moment: find sender and recipient, choose the service,
/// create the shipment.
fn happen(g: &mut Game, p: Pending, out: &mut Out) {
    let seed = g.state.settings.seed;
    let d = g.content.chain.demand.clone();
    let c = p.citizen;
    let ci = c.index();
    let city = g.state.citizens.city[ci];
    let country = g.state.cities[usize::from(city)].country;
    let r = |salt: u64| roll(seed, c.0.into(), p.day, p.kind.salt() ^ salt);
    let me = citizen_party(g, c);
    let (sender, recipient, cause, label, tier, add_ons, payer_citizen) = match p.kind {
        Kind::Gift | Kind::PrivateMail => {
            let contacts = g.state.chain.demand.contacts_of(c);
            if contacts.is_empty() {
                return;
            }
            let other = CitizenId(contacts[r(1) as usize % contacts.len()]);
            let (tier, adds, cause) = if p.kind == Kind::Gift {
                (
                    weighted(&d.gift_tiers_permille, r(2)),
                    add_ons(&d.gift_add_ons_permille, |k| r(16 + k)),
                    Occasion::Gift,
                )
            } else {
                (
                    "letter".to_string(),
                    add_ons(&d.letter_add_ons_permille, |k| r(16 + k)),
                    Occasion::PrivateMail,
                )
            };
            (me, citizen_party(g, other), cause, Label::Handwritten, tier, adds, true)
        }
        Kind::Order | Kind::Invoice | Kind::Notice => {
            let want = match p.kind {
                Kind::Order => BuildingKind::Shop,
                Kind::Invoice => BuildingKind::Workplace,
                _ => BuildingKind::Authority,
            };
            let Some(b) = building_of(g, city, want, r(3)) else {
                return;
            };
            let kind = if p.kind == Kind::Notice {
                PartyKind::Authority
            } else {
                PartyKind::Business
            };
            let (tier, adds, cause) = match p.kind {
                Kind::Order => (
                    weighted(&d.order_tiers_permille, r(2)),
                    add_ons(&d.order_add_ons_permille, |k| r(16 + k)),
                    Occasion::Order { merchant: b },
                ),
                Kind::Invoice => (
                    "letter".to_string(),
                    add_ons(&d.letter_add_ons_permille, |k| r(16 + k)),
                    Occasion::Invoice,
                ),
                _ => (
                    "letter".to_string(),
                    add_ons(&d.letter_add_ons_permille, |k| r(16 + k)),
                    Occasion::Notice,
                ),
            };
            (party(g, kind, b), me, cause, Label::Printed, tier, adds, false)
        }
        Kind::Return => {
            let Some(o) = p.original.and_then(|id| g.state.chain.parcel.get(id)) else {
                return;
            };
            (
                me,
                o.sender,
                Occasion::Return { original: o.id },
                Label::Printed,
                o.tier.0.clone(),
                Vec::new(),
                false,
            )
        }
    };
    let Ok(tier) = ParcelTierId::new(tier) else {
        return;
    };
    // the service: a return goes with the service of its order (A-52)
    let fixed = match cause {
        Occasion::Return { original } => g.state.chain.parcel.get(original).map(|o| o.service),
        _ => None,
    };
    let candidates: Vec<FirmId> = (0..g.state.firms.len() as u32)
        .map(FirmId)
        .filter(|&f| fixed.is_none_or(|x| x == f) && reaches(g, f, &recipient))
        .collect();
    if candidates.is_empty() {
        count(g, country, p.kind).no_route += 1;
        return;
    }
    let mut offers: Vec<Offer> = candidates
        .iter()
        .map(|&f| Offer {
            firm: f,
            postage: parcel::postage(g, f, &tier, &add_ons).0,
            reputation: reputation(g, f, country),
            loyalty: loyalty(g, c, f),
            detour_m: detour_m(g, c, f),
        })
        .collect();
    let mut pick = offers[choose(&d, &offers, payer_citizen, r(4))];
    if payer_citizen {
        let have = g.state.citizens.wealth_cents[ci];
        if pick.postage > have {
            // question 6: the cheapest one, or none
            offers.sort_by_key(|o| (o.postage, o.firm));
            match offers.first() {
                Some(o) if o.postage <= have => pick = *o,
                _ => {
                    count(g, country, p.kind).no_money += 1;
                    return;
                }
            }
        }
    }
    let at = match sender.kind {
        PartyKind::Citizen(s) => Place::Citizen(s),
        _ => Place::Doorstep(sender.address),
    };
    parcel::create(
        g,
        out,
        Cause::Rule {
            rule: p.kind.rule().into(),
        },
        NewParcel {
            tier,
            add_ons,
            sender,
            recipient,
            cause,
            label,
            service: pick.firm,
            at,
        },
    );
    count(g, country, p.kind).created += 1;
}

/// A building of `kind` in the town by roll, or anywhere if the town has
/// none.
fn building_of(g: &Game, city: u16, kind: BuildingKind, r: u64) -> Option<BuildingId> {
    let in_town: Vec<u32> = (0..g.state.buildings.len() as u32)
        .filter(|&b| {
            let x = &g.state.buildings[b as usize];
            x.kind == kind && x.city.0 == city
        })
        .collect();
    let pool = if in_town.is_empty() {
        (0..g.state.buildings.len() as u32)
            .filter(|&b| g.state.buildings[b as usize].kind == kind)
            .collect()
    } else {
        in_town
    };
    (!pool.is_empty()).then(|| BuildingId(pool[r as usize % pool.len()]))
}

fn weighted(list: &[(String, u32)], r: u64) -> String {
    let mut x = r % 1000;
    for (t, p) in list {
        if x < u64::from(*p) {
            return t.clone();
        }
        x -= u64::from(*p);
    }
    list.last().map_or_else(|| "s".into(), |(t, _)| t.clone())
}

fn add_ons(list: &[(String, u32)], r: impl Fn(u64) -> u64) -> Vec<AddOnId> {
    list.iter()
        .enumerate()
        .filter(|(k, (_, p))| r(*k as u64) % 1000 < u64::from(*p))
        .filter_map(|(_, (a, _))| AddOnId::new(a.clone()).ok())
        .collect()
}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}
