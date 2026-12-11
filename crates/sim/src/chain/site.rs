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
use townkit::params::GroundUse;

/// Save format of this track's state. Raise it by one whenever
/// `SiteState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

// ----- data -----

pub use content::chain::sites::{SitesBalance, hours_valid};

/// The values of `balance/sites.ron`.
pub fn rules(g: &Game) -> &SitesBalance {
    &g.content.chain.sites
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
    /// Sites that close once they are empty, so that the tick looks at
    /// these only and not at every site (B-88).
    #[serde(default)]
    pub closing: BTreeSet<SiteId>,
    /// The site in a rented building, so that an arriving citizen finds it
    /// without looking at every site (B-88).
    #[serde(default)]
    pub by_building: BTreeMap<BuildingId, SiteId>,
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
pub fn roles_of(g: &Game, c: &Contents) -> Vec<SiteRole> {
    roles_with(c, &rules(g).roles)
}

/// Roles of `c` with the given thresholds.
pub fn roles_with(c: &Contents, need: &content::chain::sites::RoleNeeds) -> Vec<SiteRole> {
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
    site(g, id).map_or_else(Vec::new, |s| roles_of(g, &s.contents))
}

pub fn has_role(g: &Game, id: SiteId, role: SiteRole) -> bool {
    roles(g, id).contains(&role)
}

pub fn city_of(g: &Game, id: SiteId) -> Option<CityId> {
    site(g, id).map(|s| s.city)
}

/// The building a rented site stands in.
/// The site of any firm in a building, if one rents it.
pub fn in_building(g: &Game, building: BuildingId) -> Option<SiteId> {
    g.state.chain.site.by_building.get(&building).copied()
}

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

// ----- opening sites for track K -----

/// Open a site on a lot the firm owns (track K, before its first build).
/// Starts empty, without roles, with the default hours.
pub(crate) fn open_on_lot(g: &mut Game, firm: FirmId, lot: LotId) -> Option<SiteId> {
    let l = g.state.lots.get(lot.index())?;
    if l.owner != firm {
        return None;
    }
    let city = l.city;
    Some(add_site(g, firm, city, Ground::OwnLot { lot }, rules(g).default_hours.clone()))
}

/// Track K reports what stands in a site after every change. The delivery
/// vehicles stay as they are: they come from the fleet
/// (`set_delivery_vehicles`), not from the build.
///
/// Reports `site.roles_changed` when the roles change and `staff.released`
/// for posts that are gone, with `cause` (K's build event).
pub(crate) fn set_contents(g: &mut Game, id: SiteId, contents: Contents, cause: &Cause, out: &mut Out) {
    let Some(s) = g.state.chain.site.sites.get(&id) else {
        return;
    };
    let new = Contents {
        delivery_vehicles: s.contents.delivery_vehicles,
        ..contents
    };
    change_contents(g, id, new, cause, out);
}

fn change_contents(g: &mut Game, id: SiteId, new: Contents, cause: &Cause, out: &mut Out) {
    let Some(s) = g.state.chain.site.sites.get(&id) else {
        return;
    };
    let old = roles_of(g, &s.contents);
    let now = roles_of(g, &new);
    if let Some(s) = g.state.chain.site.sites.get_mut(&id) {
        s.contents = new;
    }
    if old != now {
        out.push((
            cause.clone(),
            Event::SiteRolesChanged {
                site: id,
                old,
                new: now,
            },
        ));
    }
    super::staff::fit_posts(g, id, cause, out);
}

/// The fleet (track C) reports how many delivery vehicles a site has.
#[allow(dead_code)] // called by track K
pub(crate) fn set_delivery_vehicles(g: &mut Game, id: SiteId, vehicles: u16, cause: &Cause, out: &mut Out) {
    let Some(s) = g.state.chain.site.sites.get(&id) else {
        return;
    };
    let new = Contents {
        delivery_vehicles: vehicles,
        ..s.contents.clone()
    };
    change_contents(g, id, new, cause, out);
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
        .filter(|s| s.city.0 == city && !s.closing && roles_of(g, &s.contents).contains(&SiteRole::Acceptance))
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
    let kiosk_cells = rules(g).kiosk_store_cells;
    let st = &mut g.state.chain.site;
    let id = SiteId(st.next_site);
    st.next_site += 1;
    let contents = match ground {
        Ground::RentedCounter { .. } => Contents {
            counters: 1,
            customer_door: true,
            store_cells: kiosk_cells,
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
    if let Ground::RentedCounter { building } | Ground::RentedShop { building, .. } = ground {
        st.by_building.insert(building, id);
    }
    id
}

// ----- money -----

/// Account of the landlord of a city: the collective landlord account
/// (Keith 10.12.2026, question B 4); it may go below zero like any daily cost.
pub(crate) fn landlord(_g: &Game, city: CityId) -> Account {
    Account::Landlord(city)
}

/// Account of the operator of a kiosk or shop that rents out a counter.
pub(crate) fn operator(_g: &Game, building: BuildingId) -> Account {
    Account::Business(building)
}

fn cash(g: &Game, firm: FirmId) -> Cents {
    g.state.ledger.balance(&Account::Firm(firm))
}

fn licensed(g: &Game, firm: FirmId, country: CountryId) -> bool {
    country == g.home_country(firm)
        || g.state.licensing.get(firm, country).is_some_and(|l| l.active)
}

/// Rent of a shop for one day.
fn shop_rent(g: &Game, area_m2: u32) -> Cents {
    Cents(rules(g).shop_rent_cents_per_m2_day * i64::from(area_m2))
}

// ----- tick and day -----

/// Every tick: sites that are closing close once they are empty.
pub(crate) fn step(g: &mut Game, _tick: Tick, out: &mut Out) {
    if g.state.chain.site.closing.is_empty() {
        return;
    }
    let closing: Vec<SiteId> = g.state.chain.site.closing.iter().copied().collect();
    for id in closing {
        if is_empty(g, id) {
            finish_close(
                g,
                id,
                Cause::Rule {
                    rule: "site.closed_when_empty".into(),
                },
                out,
            );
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
        g.book(
            Account::Firm(firm),
            to,
            shop_rent(g, area),
            MoneyReason::Rent,
            Cause::Event { id: day_event },
            out,
        );
    }
}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let st = &g.state.chain.site;
    let closing: BTreeSet<SiteId> = st.sites.values().filter(|s| s.closing).map(|s| s.id).collect();
    let rented: BTreeMap<BuildingId, SiteId> = st
        .sites
        .values()
        .filter_map(|s| match s.ground {
            Ground::RentedCounter { building } | Ground::RentedShop { building, .. } => Some((building, s.id)),
            Ground::OwnLot { .. } => None,
        })
        .collect();
    if closing != st.closing || rented != st.by_building {
        g.violation(
            out,
            "E-SIM-0014",
            "capacity.respected",
            "the lists of closing and rented sites do not match the sites".to_string(),
        );
    }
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
        return Err(Reject::new(RejectCode::SiteRentUnknownBuilding)
            .arg("building", i64::from(building.0)));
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
        return Err(Reject::new(RejectCode::SiteRentTaken)
            .arg("building", i64::from(building.0)));
    }
    let country = g.state.cities[city.index()].country;
    if !licensed(g, firm, country) {
        return Err(Reject::new(RejectCode::SiteRentNoLicense)
            .arg("building", i64::from(building.0)));
    }
    let ground = match kind {
        RentKind::Counter => {
            // a kiosk, or a shop in business on the ground floor
            let fits = kind_of == BuildingKind::Shop
                && matches!(ground, Some(GroundUse::Kiosk) | None)
                && !g.state.chain.site.vacant.contains(&building);
            if !fits {
                return Err(Reject::new(RejectCode::SiteRentNotForRent)
                    .arg("building", i64::from(building.0)));
            }
            Ground::RentedCounter { building }
        }
        // pitches in the street need the plots of track P
        RentKind::Pitch => {
            return Err(Reject::new(RejectCode::SiteRentNotForRent)
                .arg("building", i64::from(building.0)));
        }
        RentKind::Shop => {
            if !g.state.chain.site.vacant.contains(&building) {
                return Err(Reject::new(RejectCode::SiteRentOccupied)
                    .arg("building", i64::from(building.0)));
            }
            let area_m2 = footprint.0 * footprint.1;
            let rent = shop_rent(g, area_m2);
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
        Ground::RentedCounter { .. } => rules(g).operator_hours.clone(),
        _ => rules(g).default_hours.clone(),
    };
    if let Ground::RentedShop { .. } = ground {
        g.state.chain.site.vacant.remove(&building);
    }
    let site = add_site(g, firm, city, ground, hours);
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
    own_site(g, cx.firm, id, RejectCode::SiteCloseNotYourSite)?;
    if is_empty(g, id) {
        let cause = cx.cause.clone();
        finish_close(g, id, cause, &mut cx.out);
    } else if let Some(s) = g.state.chain.site.sites.get_mut(&id) {
        s.closing = true;
        g.state.chain.site.closing.insert(id);
        // it closes when the last shipment and customer are out; the
        // earliest is now
        cx.emit(Event::SiteClosing {
            site: id,
            closes: cx.tick,
        });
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
    let s = own_site(g, cx.firm, id, RejectCode::SiteSetHoursNotYourSite)?;
    if matches!(s.ground, Ground::RentedCounter { .. }) {
        return Err(Reject::new(RejectCode::SiteSetHoursOperatorHours).arg("site", i64::from(id.0)));
    }
    if hours.is_empty() || !hours_valid(hours) {
        return Err(Reject::new(RejectCode::SiteSetHoursBadHours).arg("site", i64::from(id.0)));
    }
    let mut sorted = hours.to_vec();
    sorted.sort();
    if let Some(s) = g.state.chain.site.sites.get_mut(&id) {
        s.hours = sorted.clone();
    }
    let cause = cx.cause.clone();
    super::staff::fit_posts(g, id, &cause, &mut cx.out);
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
/// `not_yours` is the command's own code for another firm's site.
fn own_site(g: &Game, firm: FirmId, id: SiteId, not_yours: RejectCode) -> Result<&Site, Reject> {
    match site(g, id) {
        None => Err(Reject::new(RejectCode::UnknownSite).arg("site", i64::from(id.0))),
        Some(s) if s.firm != firm => Err(Reject::new(not_yours).arg("site", i64::from(id.0))),
        Some(s) => Ok(s),
    }
}

/// True if no shipment and no customer is in the site.
fn is_empty(g: &Game, id: SiteId) -> bool {
    super::counter::is_empty(g, id)
}

fn finish_close(g: &mut Game, id: SiteId, cause: Cause, out: &mut Out) {
    g.state.chain.site.closing.remove(&id);
    super::staff::release_site(g, id, &cause, out);
    let Some(s) = g.state.chain.site.sites.remove(&id) else {
        return;
    };
    if let Ground::RentedCounter { building } | Ground::RentedShop { building, .. } = s.ground {
        g.state.chain.site.by_building.remove(&building);
    }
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
    use super::counter;
    let mut view = SiteInfoView {
        implemented: true,
        site: Some(s.id),
        firm: Some(s.firm),
        rent: match s.ground {
            Ground::RentedCounter { .. } => Some(RentKind::Counter),
            Ground::RentedShop { .. } => Some(RentKind::Shop),
            Ground::OwnLot { .. } => None,
        },
        city: Some(s.city),
        building: building_of(g, id),
        lot: match s.ground {
            Ground::OwnLot { lot } => Some(lot),
            _ => None,
        },
        roles: roles_of(g, &s.contents),
        hours: s.hours.clone(),
        open: is_open(g, id, g.state.tick),
        closing: s.closing.then_some(g.state.tick),
        brand: g.state.chain.site.brands.get(&s.firm).map(|b| b.style),
        ..SiteInfoView::default()
    };
    if own {
        view.store_capacity = s.contents.store_cells;
        view.store_used = counter::store_used(g, id);
        view.posts = super::staff::post_rows(g, id);
        view.queue = counter::queue(g, id);
        view.backlog = view.queue.len() as u32;
        view.pickups = g.state.chain.counter.pickups.values().filter(|w| w.site == id).count() as u32;
        view.lockers = counter::locker_rows(g, id);
    }
    let mut v = serde_json::to_value(view).expect("views serialize");
    // more detail than the contract's view, for tests and tools
    v["kind"] = serde_json::json!(s.ground.name());
    if let Ground::RentedShop { area_m2, .. } = s.ground {
        v["area_m2"] = serde_json::json!(area_m2);
    }
    if own {
        v["staffed_now"] = serde_json::json!(super::staff::staffed_now(g, id, g.state.tick));
        v["serving"] = serde_json::json!(counter::serving(g, id));
        v["mailbox"] = serde_json::json!(counter::mailbox(g, id).len());
        v["locker"] = serde_json::json!(counter::locker(g, id).len());
    }
    Ok(v)
}

// Events of this track: `site.rented`, `site.closed`, `firm.brand_changed`.

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> SitesBalance {
        content::ContentSet::load_repo_default()
            .expect("valid content")
            .content
            .chain
            .sites
    }

    #[test]
    fn the_data_file_is_valid() {
        assert!(data().problems().is_empty(), "{:?}", data().problems());
    }

    #[test]
    fn b06_to_b10_roles_follow_from_the_contents() {
        let need = data().roles;
        let c = |f: fn(&mut Contents)| {
            let mut c = Contents::default();
            f(&mut c);
            roles_with(&c, &need)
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
        let mut b = data();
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
        let mut out = Vec::new();
        g.book(
            Account::Firm(firm),
            Account::Upkeep,
            Cents(have.0 - cents),
            MoneyReason::Rent,
            Cause::WorldGen,
            &mut out,
        );
    }

    /// Put what track K would build into a site (until `grid.place` works).
    pub fn with_contents(g: &mut Game, site: SiteId, contents: Contents) {
        set_contents(g, site, contents, &Cause::WorldGen, &mut Vec::new());
    }

    /// Delivery vehicles of a site, as track K sets them.
    pub fn with_vehicles(g: &mut Game, site: SiteId, vehicles: u16) {
        set_delivery_vehicles(g, site, vehicles, &Cause::WorldGen, &mut Vec::new());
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

    /// `n` sites of `firm` in the first town on lots that are only numbers
    /// (load test B-88: what a site costs in the tick, not where it stands).
    pub fn with_many_sites(g: &mut Game, firm: FirmId, n: u32, contents: Contents) -> Vec<SiteId> {
        let city = CityId(0);
        let hours = rules(g).default_hours.clone();
        (0..n)
            .map(|i| {
                let id = add_site(g, firm, city, Ground::OwnLot { lot: LotId(u32::MAX - i) }, hours.clone());
                set_contents(g, id, contents.clone(), &Cause::WorldGen, &mut Vec::new());
                id
            })
            .collect()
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
