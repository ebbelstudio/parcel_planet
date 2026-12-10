//! Track B (Spur B), section S1, S2: sites, roles, rent of counters and shops, firm brand.
//!
//! Owned by track B. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! A site has no type (B-03): it is a piece of ground a firm uses, and its
//! roles follow from what stands in it (`Contents`, filled by track K when
//! parts are placed, fixed for a rented counter). Three grounds, the same
//! for every firm (`docs/specs/sendungskette.md`, "Annahme"):
//!
//! | Ground | Costs | Hours |
//! | --- | --- | --- |
//! | counter in a kiosk or shop | commission per shipment to the operator | the operator's |
//! | empty shop | rent per day to the landlord of the city | set by the firm |
//! | own lot (track K builds) | land tax (estate) | set by the firm |
//!
//! Interfaces for the other tracks (read only unless named):
//!
//! - `site`, `sites_of`, `roles`, `has_role`, `city_of`, `building_of`,
//!   `hours`, `is_open`: read a site (C, E, G, H, K, O).
//! - `open_on_lot`, `set_contents`: track K opens a site on a bought lot and
//!   reports what stands in it after every change.
//! - `rented_hull_refusal`: track K asks before changing a hull (B-22).
//! - `book`: one money transfer with its `money.transferred` event.

use super::{Cx, Out};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use content::BuildingKind;
use protocol::chain::{BrandStyle, RentKind, Shift, SiteInfoView, SiteRole};
use protocol::{
    Account, BuildingId, Cause, Cents, CityId, CountryId, Event, EventId, FirmId, LotId,
    MoneyReason, Reject, RejectCode, SiteId, Tick,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use townkit::params::GroundUse;

/// Save format of this track's state. Raise it by one whenever
/// `SiteState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

// ----- data -----

/// Values of `balance/sites.ron`.
///
/// Until track 0 brings the file into `ContentSet::chain` (contract
/// amendment of track B), the file is compiled in and read once; the values
/// still live only in the data file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitesBalance {
    /// Opening hours of a kiosk or shop that rents out a counter.
    pub operator_hours: Vec<Shift>,
    /// Hours a rented shop or own site starts with.
    pub default_hours: Vec<Shift>,
    /// Store cells behind a rented counter.
    pub kiosk_store_cells: u32,
    pub counter_commission_cents: i64,
    pub pickup_commission_cents: i64,
    pub shop_rent_cents_per_m2_day: i64,
    pub counter_wage_cents_per_day: i64,
    pub service_seconds_by_tier: Vec<TierSeconds>,
    pub service_seconds_by_add_on: Vec<AddOnSeconds>,
    pub queue_patience_minutes: u32,
    pub queue_left_loyalty: u32,
    pub pickup_days: u32,
    /// Store cells per parcel tier; letters by `letters_per_cell`.
    pub store_cells_by_tier: Vec<TierCells>,
    pub letters_per_cell: u32,
    /// Compartments of one locker module per tier.
    pub locker_compartments: Vec<TierCount>,
    /// Letters a mailbox holds.
    pub mailbox_letters: u32,
    /// What a site needs for each role (table "Rollen aus dem Inhalt").
    pub roles: RoleNeeds,
}

/// Thresholds of the table "Rollen aus dem Inhalt" (K-55).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleNeeds {
    /// Sorting: destinations of the sorter at least.
    pub sorting_min_targets: u16,
    /// Letters: compartments of the letter line at least.
    pub letters_min_targets: u16,
    /// Delivery: delivery vehicles at the site at least.
    pub delivery_min_vehicles: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierSeconds {
    pub tier: protocol::ParcelTierId,
    pub seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddOnSeconds {
    pub add_on: protocol::AddOnId,
    pub seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierCells {
    pub tier: protocol::ParcelTierId,
    pub cells: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierCount {
    pub tier: protocol::ParcelTierId,
    pub count: u32,
}

const SITES_RON: &str = include_str!("../../../../balance/sites.ron");

impl SitesBalance {
    /// Parse the text of `balance/sites.ron`.
    pub fn parse(text: &str) -> Result<SitesBalance, String> {
        ron::from_str(text).map_err(|e| e.to_string())
    }

    /// Problems with the values (negative money, zero patience, bad hours).
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (name, v) in [
            ("counter_commission_cents", self.counter_commission_cents),
            ("pickup_commission_cents", self.pickup_commission_cents),
            ("shop_rent_cents_per_m2_day", self.shop_rent_cents_per_m2_day),
            ("counter_wage_cents_per_day", self.counter_wage_cents_per_day),
        ] {
            if v < 0 {
                out.push(format!("{name} must not be negative"));
            }
        }
        if self.queue_patience_minutes == 0 {
            out.push("queue_patience_minutes must be at least 1".into());
        }
        if self.kiosk_store_cells == 0 {
            out.push("kiosk_store_cells must be at least 1".into());
        }
        if self.letters_per_cell == 0 || self.mailbox_letters == 0 {
            out.push("letters_per_cell and mailbox_letters must be at least 1".into());
        }
        if self.store_cells_by_tier.iter().any(|t| t.cells == 0) {
            out.push("store_cells_by_tier must be at least 1".into());
        }
        if self.pickup_days == 0 {
            out.push("pickup_days must be at least 1".into());
        }
        for (name, hours) in [
            ("operator_hours", &self.operator_hours),
            ("default_hours", &self.default_hours),
        ] {
            if hours.is_empty() || !hours_valid(hours) {
                out.push(format!("{name} must be valid hours"));
            }
        }
        out
    }
}

/// The values of `balance/sites.ron`.
pub fn rules() -> &'static SitesBalance {
    static RULES: OnceLock<SitesBalance> = OnceLock::new();
    RULES.get_or_init(|| SitesBalance::parse(SITES_RON).expect("balance/sites.ron is valid"))
}

// ----- state -----

/// State of track B. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteState {
    /// How each firm shows itself (`firm.set_brand`).
    pub brands: BTreeMap<FirmId, Brand>,
    /// Every open site by id; closed sites are removed.
    pub sites: BTreeMap<SiteId, Site>,
    /// Next site id; ids are never given twice.
    pub next_site: u32,
    /// Empty shops a firm may rent. Until track P marks shops in
    /// `city.plots`, the test worlds set them (`testkit`).
    pub vacant: BTreeSet<BuildingId>,
}

/// Brand of a firm: colour only or colour with logo, colour as 0xRRGGBB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brand {
    pub style: BrandStyle,
    pub color_rgb: u32,
}

/// One site of a firm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub id: SiteId,
    pub firm: FirmId,
    pub city: CityId,
    pub ground: Ground,
    /// Opening hours in local time of the city (`site.set_hours`).
    pub hours: Vec<Shift>,
    /// What stands in the site; the roles follow from it.
    pub contents: Contents,
    /// Closing: takes nothing in and closes by itself when empty
    /// (Keith 10.12.2026, question B 10).
    pub closing: bool,
    pub opened: Tick,
}

/// Where a site stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ground {
    /// A counter rented in a kiosk or shop; the operator's staff serve.
    RentedCounter { building: BuildingId },
    /// A whole empty shop, ground floor only, hull fixed.
    RentedShop { building: BuildingId, area_m2: u32 },
    /// A lot the firm bought (`lot.buy`); track K builds on it.
    OwnLot { lot: LotId },
}

impl Ground {
    /// Name of the ground as `site.info` shows it.
    pub fn name(self) -> &'static str {
        match self {
            Ground::RentedCounter { .. } => "rented_counter",
            Ground::RentedShop { .. } => "rented_shop",
            Ground::OwnLot { .. } => "own_lot",
        }
    }
}

/// What stands in a site, as far as roles and capacities need it. Track K
/// reports it after every change of walls and parts (`set_contents`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contents {
    /// Counters; each gives one post per shift.
    pub counters: u16,
    /// A door customers can come in through.
    pub customer_door: bool,
    /// Store cells of the shelves.
    pub store_cells: u32,
    /// Locker modules.
    pub lockers: u16,
    /// Street or wall mailboxes.
    pub mailboxes: u16,
    /// Unloading points.
    pub unload: bool,
    pub scanner: bool,
    /// Destinations of the sorter (chutes, compartments).
    pub targets: u16,
    /// A loading gate, or a parking space with a loading point.
    pub loading: bool,
    /// Delivery vehicles parked at the site.
    pub delivery_vehicles: u16,
    /// A crane or loading area at a quay, track or apron.
    pub transshipment: bool,
    /// Parking spaces, fuel pump, charging point or service bay.
    pub fleet: bool,
    /// A letter line with sorting compartments.
    pub letter_line: bool,
}

/// Roles from the table "Rollen aus dem Inhalt". Never stored: derived
/// again whenever asked (B-11).
pub fn roles_of(c: &Contents) -> Vec<SiteRole> {
    roles_with(c, &rules().roles)
}

/// Roles of `c` with the given thresholds.
pub fn roles_with(c: &Contents, need: &RoleNeeds) -> Vec<SiteRole> {
    let mut roles = Vec::new();
    if (c.counters > 0 && c.customer_door) || c.lockers > 0 || c.mailboxes > 0 {
        roles.push(SiteRole::Acceptance);
    }
    if c.unload && c.scanner && c.targets >= need.sorting_min_targets.max(1) {
        roles.push(SiteRole::Sorting);
    }
    if c.loading && c.delivery_vehicles >= need.delivery_min_vehicles.max(1) {
        roles.push(SiteRole::Delivery);
    }
    if c.transshipment {
        roles.push(SiteRole::Transshipment);
    }
    if c.fleet {
        roles.push(SiteRole::Fleet);
    }
    if c.letter_line && c.targets >= need.letters_min_targets.max(1) {
        roles.push(SiteRole::Letters);
    }
    roles
}

// ----- reading a site (interface for the other tracks) -----

/// A site, if open.
pub fn site(g: &Game, id: SiteId) -> Option<&Site> {
    g.state.chain.site.sites.get(&id)
}

/// All open sites of a firm, by id.
pub fn sites_of(g: &Game, firm: FirmId) -> impl Iterator<Item = &Site> {
    g.state
        .chain
        .site
        .sites
        .values()
        .filter(move |s| s.firm == firm)
}

/// Roles of a site now (empty if it is not open).
pub fn roles(g: &Game, id: SiteId) -> Vec<SiteRole> {
    site(g, id).map_or_else(Vec::new, |s| roles_of(&s.contents))
}

pub fn has_role(g: &Game, id: SiteId, role: SiteRole) -> bool {
    roles(g, id).contains(&role)
}

pub fn city_of(g: &Game, id: SiteId) -> Option<CityId> {
    site(g, id).map(|s| s.city)
}

/// The building a rented site stands in.
pub fn building_of(g: &Game, id: SiteId) -> Option<BuildingId> {
    site(g, id).and_then(|s| match s.ground {
        Ground::RentedCounter { building } | Ground::RentedShop { building, .. } => {
            Some(building)
        }
        Ground::OwnLot { .. } => None,
    })
}

/// Opening hours of a site in local time.
pub fn hours(g: &Game, id: SiteId) -> &[Shift] {
    site(g, id).map_or(&[], |s| &s.hours)
}

/// True if `hours` cover the local time of `city` at `tick`.
pub fn hours_cover(g: &Game, city: CityId, hours: &[Shift], tick: Tick) -> bool {
    let t = g.local.time(&g.rules.clock, city.index(), tick);
    let minute = u16::from(t.hour) * 60 + u16::from(t.minute);
    // a shift past midnight belongs to the day it began
    let yesterday = (t.weekday + days_per_week(g) - 1) % days_per_week(g);
    hours.iter().any(|h| {
        let end = h.start_minute + h.minutes;
        (bit(h.weekdays, t.weekday) && minute >= h.start_minute && minute < end.min(1440))
            || (end > 1440 && bit(h.weekdays, yesterday) && minute < end - 1440)
    })
}

/// True if the site is open at `tick` in the local time of its city.
pub fn is_open(g: &Game, id: SiteId, tick: Tick) -> bool {
    site(g, id).is_some_and(|s| !s.closing && hours_cover(g, s.city, &s.hours, tick))
}

/// Track K asks before it changes the hull of a site: a rented shop keeps
/// its walls, floors and openings (B-22). `None` means the change is
/// allowed.
pub fn rented_hull_refusal(g: &Game, id: SiteId) -> Option<Reject> {
    match site(g, id)?.ground {
        Ground::RentedCounter { .. } | Ground::RentedShop { .. } => Some(
            Reject::new(RejectCode::BuildFloorRentedHull).arg("site", i64::from(id.0)),
        ),
        Ground::OwnLot { .. } => None,
    }
}

fn bit(weekdays: u8, day: u8) -> bool {
    day < 8 && weekdays & (1 << day) != 0
}

fn days_per_week(g: &Game) -> u8 {
    g.rules.clock.days_per_week.clamp(1, 8) as u8
}

/// Hours are valid if each shift starts within the day, lasts 1 to 1440
/// minutes and names at least one weekday.
pub fn hours_valid(hours: &[Shift]) -> bool {
    hours
        .iter()
        .all(|h| h.start_minute < 1440 && h.minutes > 0 && h.minutes <= 1440 && h.weekdays != 0)
}

// ----- opening sites for track K -----

/// Open a site on a lot the firm owns (track K, before its first build).
/// Starts empty, without roles, with the default hours.
pub(crate) fn open_on_lot(g: &mut Game, firm: FirmId, lot: LotId) -> Option<SiteId> {
    let l = g.state.lots.get(lot.index())?;
    if l.owner != firm {
        return None;
    }
    let city = l.city;
    Some(add_site(g, firm, city, Ground::OwnLot { lot }, rules().default_hours.clone()))
}

/// Track K reports what stands in a site after every change. The delivery
/// vehicles stay as they are: they come from the fleet
/// (`set_delivery_vehicles`), not from the build.
pub(crate) fn set_contents(g: &mut Game, id: SiteId, contents: Contents) {
    if let Some(s) = g.state.chain.site.sites.get_mut(&id) {
        let vehicles = s.contents.delivery_vehicles;
        s.contents = Contents {
            delivery_vehicles: vehicles,
            ..contents
        };
    }
    super::staff::fit_posts(g, id);
}

/// The fleet (track C) reports how many delivery vehicles a site has.
#[allow(dead_code)] // called by track K
pub(crate) fn set_delivery_vehicles(g: &mut Game, id: SiteId, vehicles: u16) {
    if let Some(s) = g.state.chain.site.sites.get_mut(&id) {
        s.contents.delivery_vehicles = vehicles;
    }
}

/// Track K: the first build session on a lot was cancelled (K-37). A site
/// on an own lot with nothing in it and nobody hired disappears again.
#[allow(dead_code)] // called by track K
pub(crate) fn discard_unbuilt(g: &mut Game, id: SiteId) -> bool {
    let unbuilt = site(g, id).is_some_and(|s| {
        matches!(s.ground, Ground::OwnLot { .. }) && s.contents == Contents::default()
    }) && !g.state.chain.staff.jobs.values().any(|(s, _)| *s == id);
    if unbuilt {
        g.state.chain.site.sites.remove(&id);
    }
    unbuilt
}

/// Detour in metres for `citizen` to the nearest acceptance point of
/// `firm` in their city, from home and back the straight way (track A,
/// choice of service). `None` if the firm has none there.
pub fn detour_m(g: &Game, citizen: protocol::CitizenId, firm: FirmId) -> Option<u32> {
    let c = &g.state.citizens;
    let city = c.city[citizen.index()];
    let home = g.state.buildings.get(c.home[citizen.index()] as usize)?.pos;
    sites_of(g, firm)
        .filter(|s| s.city.0 == city && !s.closing && roles_of(&s.contents).contains(&SiteRole::Acceptance))
        .filter_map(|s| position(g, s.id))
        .filter(|p| p.face == home.face)
        .map(|p| 2 * (p.x_m.abs_diff(home.x_m) + p.y_m.abs_diff(home.y_m)))
        .min()
}

/// Where a site stands: the building it rents. Sites on own lots get their
/// position with track K's first build.
pub fn position(g: &Game, id: SiteId) -> Option<crate::world::WorldPos> {
    building_of(g, id).and_then(|b| g.state.buildings.get(b.index())).map(|b| b.pos)
}

fn add_site(g: &mut Game, firm: FirmId, city: CityId, ground: Ground, hours: Vec<Shift>) -> SiteId {
    let st = &mut g.state.chain.site;
    let id = SiteId(st.next_site);
    st.next_site += 1;
    let contents = match ground {
        Ground::RentedCounter { .. } => Contents {
            counters: 1,
            customer_door: true,
            store_cells: rules().kiosk_store_cells,
            ..Contents::default()
        },
        _ => Contents::default(),
    };
    st.sites.insert(
        id,
        Site {
            id,
            firm,
            city,
            ground,
            hours,
            contents,
            closing: false,
            opened: g.state.tick,
        },
    );
    id
}

// ----- money -----

/// Book `amount` from one account to another and return the
/// `money.transferred` event. Citizens keep their money in
/// `Citizens::wealth_cents`; all other accounts in the ledger.
pub(crate) fn book(g: &mut Game, from: Account, to: Account, amount: Cents, reason: MoneyReason) -> Event {
    for (account, delta) in [(&from, -amount.0), (&to, amount.0)] {
        match account {
            Account::Citizen(c) => g.state.citizens.wealth_cents[c.index()] += delta,
            other => {
                *g.state
                    .ledger
                    .balances
                    .entry(other.clone())
                    .or_insert(Cents::ZERO) += Cents(delta);
            }
        }
    }
    Event::MoneyTransferred {
        from,
        to,
        amount,
        reason,
    }
}

/// Account of the landlord of a city: the collective landlord account
/// (Keith 10.12.2026, question B 4) comes with the contract amendment of
/// track 0; until then rent goes to the state of the city.
pub(crate) fn landlord(g: &Game, city: CityId) -> Account {
    Account::Country(g.state.cities[city.index()].country)
}

/// Account of the operator of a kiosk or shop that rents out a counter.
/// Until the contract amendment of track 0 brings a business account, the
/// commission goes to the operators outside the simulated economy.
pub(crate) fn operator(_g: &Game, _building: BuildingId) -> Account {
    Account::Upkeep
}

fn cash(g: &Game, firm: FirmId) -> Cents {
    g.state.ledger.balance(&Account::Firm(firm))
}

fn licensed(g: &Game, firm: FirmId, country: CountryId) -> bool {
    country == g.home_country(firm)
        || g.state.licensing.get(firm, country).is_some_and(|l| l.active)
}

/// Rent of a shop for one day.
fn shop_rent(area_m2: u32) -> Cents {
    Cents(rules().shop_rent_cents_per_m2_day * i64::from(area_m2))
}

// ----- tick and day -----

/// Every tick: sites that are closing close once they are empty.
pub(crate) fn step(g: &mut Game, _tick: Tick, out: &mut Out) {
    let closing: Vec<SiteId> = g
        .state
        .chain
        .site
        .sites
        .values()
        .filter(|s| s.closing)
        .map(|s| s.id)
        .collect();
    for id in closing {
        if is_empty(g, id) {
            let firm = g.state.chain.site.sites[&id].firm;
            finish_close(
                g,
                id,
                Cause::Rule {
                    rule: "site.closed_when_empty".into(),
                },
                out,
            );
            let _ = firm;
        }
    }
}

/// At the start of each day, after `day.started` (`day_event`): rent of
/// every rented shop to the landlord of its city.
pub(crate) fn start_day(g: &mut Game, _tick: Tick, day_event: EventId, out: &mut Out) {
    let due: Vec<(FirmId, CityId, u32)> = g
        .state
        .chain
        .site
        .sites
        .values()
        .filter_map(|s| match s.ground {
            Ground::RentedShop { area_m2, .. } => Some((s.firm, s.city, area_m2)),
            _ => None,
        })
        .collect();
    for (firm, city, area) in due {
        let to = landlord(g, city);
        let ev = book(g, Account::Firm(firm), to, shop_rent(area), MoneyReason::Rent);
        out.push((Cause::Event { id: day_event }, ev));
    }
}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let st = &g.state.chain.site;
    let mut buildings = BTreeSet::new();
    for s in st.sites.values() {
        if s.id.0 >= st.next_site || s.firm.index() >= g.state.firms.len() {
            g.violation(
                out,
                "E-SIM-0014",
                "capacity.respected",
                format!("site {} has a bad id or firm", s.id.0),
            );
        }
        if let Ground::RentedCounter { building } | Ground::RentedShop { building, .. } = s.ground
            && !buildings.insert(building)
        {
            g.violation(
                out,
                "E-SIM-0014",
                "capacity.respected",
                format!("building {} is rented twice", building.0),
            );
        }
        if let Ground::RentedShop { building, .. } = s.ground
            && st.vacant.contains(&building)
        {
            g.violation(
                out,
                "E-SIM-0014",
                "capacity.respected",
                format!("shop {} is rented and empty at once", building.0),
            );
        }
    }
}

// ----- commands -----

/// `site.rent`.
pub(crate) fn cmd_site_rent(
    g: &mut Game,
    cx: &mut Cx,
    building: BuildingId,
    kind: RentKind,
) -> Result<(), Reject> {
    let firm = cx.firm;
    let Some(b) = g.state.buildings.get(building.index()) else {
        return Err(Reject::new(RejectCode::SiteRentNotForRent)
            .arg("building", i64::from(building.0))
            .arg("why", "unknown_building"));
    };
    let (city, kind_of, type_index) = (b.city, b.kind, b.type_index);
    let ty = g
        .content
        .buildings
        .values()
        .nth(usize::from(type_index))
        .expect("type index");
    let (ground, footprint) = (ty.ground, ty.footprint_m);
    let taken = g.state.chain.site.sites.values().any(|s| {
        matches!(s.ground, Ground::RentedCounter { building: b } | Ground::RentedShop { building: b, .. } if b == building)
    });
    if taken {
        return Err(Reject::new(RejectCode::SiteRentNotForRent)
            .arg("building", i64::from(building.0))
            .arg("why", "taken"));
    }
    let country = g.state.cities[city.index()].country;
    if !licensed(g, firm, country) {
        return Err(Reject::new(RejectCode::SiteRentNotForRent)
            .arg("building", i64::from(building.0))
            .arg("why", "no_license"));
    }
    let ground = match kind {
        RentKind::Counter => {
            // a kiosk, or a shop in business on the ground floor
            let fits = kind_of == BuildingKind::Shop
                && matches!(ground, Some(GroundUse::Kiosk) | None)
                && !g.state.chain.site.vacant.contains(&building);
            if !fits {
                return Err(Reject::new(RejectCode::SiteRentNotForRent)
                    .arg("building", i64::from(building.0))
                    .arg("why", "not_rentable"));
            }
            Ground::RentedCounter { building }
        }
        RentKind::Shop => {
            if !g.state.chain.site.vacant.contains(&building) {
                return Err(Reject::new(RejectCode::SiteRentNotForRent)
                    .arg("building", i64::from(building.0))
                    .arg("why", "occupied"));
            }
            let area_m2 = footprint.0 * footprint.1;
            let rent = shop_rent(area_m2);
            let have = cash(g, firm);
            if have < rent {
                return Err(Reject::new(RejectCode::SiteRentInsufficientFunds)
                    .arg("needed", rent.0)
                    .arg("available", have.0));
            }
            Ground::RentedShop { building, area_m2 }
        }
    };
    let hours = match ground {
        Ground::RentedCounter { .. } => rules().operator_hours.clone(),
        _ => rules().default_hours.clone(),
    };
    if let Ground::RentedShop { .. } = ground {
        g.state.chain.site.vacant.remove(&building);
    }
    let site = add_site(g, firm, city, ground, hours);
    super::staff::fit_posts(g, site);
    cx.emit(Event::SiteRented {
        firm,
        site,
        building,
        kind,
    });
    Ok(())
}

/// `site.close`: a site with shipments or customers in it takes nothing
/// more in and closes by itself once it is empty (question B 10).
pub(crate) fn cmd_site_close(g: &mut Game, cx: &mut Cx, id: SiteId) -> Result<(), Reject> {
    own_site(g, cx.firm, id)?;
    if is_empty(g, id) {
        let cause = cx.cause.clone();
        finish_close(g, id, cause, &mut cx.out);
    } else if let Some(s) = g.state.chain.site.sites.get_mut(&id) {
        s.closing = true;
    }
    Ok(())
}

/// `site.set_hours`: rented shops and own sites only; a rented counter
/// keeps the operator's hours (B-44).
pub(crate) fn cmd_site_set_hours(
    g: &mut Game,
    cx: &mut Cx,
    id: SiteId,
    hours: &[Shift],
) -> Result<(), Reject> {
    let s = own_site(g, cx.firm, id)?;
    if matches!(s.ground, Ground::RentedCounter { .. }) {
        return Err(Reject::new(RejectCode::SiteSetHoursBadHours)
            .arg("site", i64::from(id.0))
            .arg("why", "operator_hours"));
    }
    if hours.is_empty() || !hours_valid(hours) {
        return Err(Reject::new(RejectCode::SiteSetHoursBadHours).arg("site", i64::from(id.0)));
    }
    let mut sorted = hours.to_vec();
    sorted.sort();
    if let Some(s) = g.state.chain.site.sites.get_mut(&id) {
        s.hours = sorted.clone();
    }
    super::staff::fit_posts(g, id);
    cx.emit(Event::SiteHoursSet {
        site: id,
        hours: sorted,
    });
    Ok(())
}

/// `firm.set_brand`.
pub(crate) fn cmd_firm_set_brand(
    g: &mut Game,
    cx: &mut Cx,
    style: BrandStyle,
    color_rgb: u32,
) -> Result<(), Reject> {
    let color_rgb = color_rgb & 0x00ff_ffff;
    g.state
        .chain
        .site
        .brands
        .insert(cx.firm, Brand { style, color_rgb });
    cx.emit(Event::FirmBrandChanged {
        firm: cx.firm,
        style,
        color_rgb,
    });
    Ok(())
}

/// The site if it exists and belongs to `firm`.
fn own_site(g: &Game, firm: FirmId, id: SiteId) -> Result<&Site, Reject> {
    match site(g, id) {
        None => Err(Reject::new(RejectCode::UnknownSite).arg("site", i64::from(id.0))),
        Some(s) if s.firm != firm => Err(Reject::new(RejectCode::UnknownSite)
            .arg("site", i64::from(id.0))
            .arg("why", "not_your_site")),
        Some(s) => Ok(s),
    }
}

/// True if no shipment and no customer is in the site.
fn is_empty(g: &Game, id: SiteId) -> bool {
    super::counter::is_empty(g, id)
}

fn finish_close(g: &mut Game, id: SiteId, cause: Cause, out: &mut Out) {
    super::staff::release_site(g, id, &cause, out);
    let Some(s) = g.state.chain.site.sites.remove(&id) else {
        return;
    };
    if let Ground::RentedShop { building, .. } = s.ground {
        g.state.chain.site.vacant.insert(building);
    }
    out.push((cause, Event::SiteClosed { firm: s.firm, site: id }));
}

// ----- query -----

/// `query.site.info`. Another firm (`viewer`) sees what one sees in the
/// world: roles and hours, not store, staff or throughput (B-04).
pub(crate) fn query_site_info(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let id = SiteId(crate::query::arg_u64(args, "site")? as u32);
    let s = site(g, id).ok_or(QueryError::NotFound {
        kind: "site",
        id: u64::from(id.0),
    })?;
    let viewer = args.get("viewer").and_then(Value::as_u64);
    let own = viewer.is_none_or(|v| v == u64::from(s.firm.0));
    let mut view = SiteInfoView {
        implemented: true,
        site: Some(s.id),
        firm: Some(s.firm),
        roles: roles_of(&s.contents),
        ..SiteInfoView::default()
    };
    if own {
        use super::counter;
        view.store_capacity = s.contents.store_cells;
        view.store_used = counter::store_used(g, id);
        view.posts = super::staff::post_rows(g, id);
        view.backlog = counter::queue(g, id).len() as u32;
    }
    let mut v = serde_json::to_value(view).expect("views serialize");
    // fields of the view that the contract amendment of track 0 adds to
    // `SiteInfoView`; until then they ride along in the answer
    v["kind"] = serde_json::json!(s.ground.name());
    v["city"] = serde_json::json!(s.city);
    v["building"] = serde_json::json!(building_of(g, id));
    v["hours"] = serde_json::json!(s.hours);
    v["open_now"] = serde_json::json!(is_open(g, id, g.state.tick));
    v["closing"] = serde_json::json!(s.closing);
    if let Ground::RentedShop { area_m2, .. } = s.ground {
        v["area_m2"] = serde_json::json!(area_m2);
    }
    if own {
        use super::counter;
        v["queue"] = serde_json::json!(counter::queue(g, id));
        v["staffed_now"] = serde_json::json!(super::staff::staffed_now(g, id, g.state.tick));
        v["serving"] = serde_json::json!(counter::serving(g, id));
        v["mailbox"] = serde_json::json!(counter::mailbox(g, id).len());
        v["locker"] = serde_json::json!(counter::locker(g, id).len());
        v["pickups"] = serde_json::json!(
            g.state.chain.counter.pickups.values().filter(|w| w.site == id).count()
        );
    }
    Ok(v)
}

// Events of this track: `site.rented`, `site.closed`, `firm.brand_changed`.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_file_is_valid() {
        assert!(rules().problems().is_empty(), "{:?}", rules().problems());
    }

    #[test]
    fn b06_to_b10_roles_follow_from_the_contents() {
        let c = |f: fn(&mut Contents)| {
            let mut c = Contents::default();
            f(&mut c);
            roles_of(&c)
        };
        use SiteRole::*;
        assert_eq!(c(|c| { c.counters = 1; c.customer_door = true }), vec![Acceptance]);
        assert_eq!(c(|c| c.counters = 1), vec![]);
        assert_eq!(c(|c| c.lockers = 1), vec![Acceptance]);
        assert_eq!(c(|c| c.mailboxes = 1), vec![Acceptance]);
        assert_eq!(c(|c| { c.unload = true; c.scanner = true; c.targets = 2 }), vec![Sorting]);
        assert_eq!(c(|c| { c.unload = true; c.scanner = true; c.targets = 1 }), vec![]);
        assert_eq!(c(|c| { c.loading = true; c.delivery_vehicles = 1 }), vec![Delivery]);
        assert_eq!(c(|c| c.loading = true), vec![]);
        assert_eq!(c(|c| c.transshipment = true), vec![Transshipment]);
        assert_eq!(c(|_| {}), vec![]);
        assert_eq!(c(|c| c.fleet = true), vec![Fleet]);
        assert_eq!(c(|c| { c.letter_line = true; c.targets = 4 }), vec![Letters]);
        assert_eq!(c(|c| c.letter_line = true), vec![]);
        assert_eq!(
            c(|c| {
                c.counters = 1;
                c.customer_door = true;
                c.unload = true;
                c.scanner = true;
                c.targets = 2;
            }),
            vec![Acceptance, Sorting]
        );
    }

    #[test]
    fn b81_bad_values_are_found() {
        let mut b = rules().clone();
        b.queue_patience_minutes = 0;
        b.counter_wage_cents_per_day = -1;
        b.kiosk_store_cells = 0;
        assert_eq!(b.problems().len(), 3);
    }

    #[test]
    fn hours_need_a_weekday_and_a_length() {
        let s = |start_minute, minutes, weekdays| Shift {
            start_minute,
            minutes,
            weekdays,
        };
        assert!(hours_valid(&[s(480, 600, 0x1f)]));
        assert!(!hours_valid(&[s(480, 0, 0x1f)]));
        assert!(!hours_valid(&[s(1440, 60, 0x1f)]));
        assert!(!hours_valid(&[s(480, 60, 0)]));
    }
}

/// Test states of track B (`testkit`).
#[cfg(feature = "testkit")]
pub mod testkit {
    use super::*;

    /// Mark a shop as empty and for rent, as track P will in `city.plots`:
    /// its workers lose their work there.
    pub fn with_vacant_shop(g: &mut Game, building: BuildingId) {
        for i in 0..g.state.citizens.len() as u32 {
            if g.state.citizens.work[i as usize] == building.0 {
                super::super::staff::set_job(g, protocol::CitizenId(i), None);
            }
        }
        g.state.chain.site.vacant.insert(building);
    }

    /// Take money from a firm until it has `cents` left (to the workshops
    /// outside the economy, so the money supply stays whole).
    pub fn with_cash(g: &mut Game, firm: FirmId, cents: i64) {
        let have = g.state.ledger.balance(&Account::Firm(firm));
        book(g, Account::Firm(firm), Account::Upkeep, Cents(have.0 - cents), MoneyReason::Rent);
    }

    /// Put what track K would build into a site (until `grid.place` works).
    pub fn with_contents(g: &mut Game, site: SiteId, contents: Contents) {
        set_contents(g, site, contents);
    }

    /// Delivery vehicles of a site, as track K sets them.
    pub fn with_vehicles(g: &mut Game, site: SiteId, vehicles: u16) {
        set_delivery_vehicles(g, site, vehicles);
    }

    /// A post shop: `counters` counters with a customer door and `cells`
    /// store cells.
    pub fn post_shop(counters: u16, cells: u32) -> Contents {
        Contents {
            counters,
            customer_door: true,
            store_cells: cells,
            ..Contents::default()
        }
    }

    /// Open a site on a lot of the firm (what track K does first).
    pub fn with_lot_site(g: &mut Game, firm: FirmId, lot: LotId) -> Option<SiteId> {
        open_on_lot(g, firm, lot)
    }

    /// Break the staff register on purpose (self-check test B-66).
    pub fn break_staff_register(g: &mut Game) {
        g.state
            .chain
            .staff
            .jobs
            .insert(protocol::CitizenId(0), (SiteId(u32::MAX), protocol::PostId(0)));
    }
}
