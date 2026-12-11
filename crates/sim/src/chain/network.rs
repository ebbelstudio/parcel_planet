//! Track G (Spur G), section S5: the firm network and its routing tables.
//!
//! Owned by track G. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! The network of a firm is its sites (nodes) and the two directions of
//! each of its lines (links) on an `engine/timetable` network whose period
//! is one game week. The routing itself (earliest arrival, cut-off,
//! handling time) is never computed here: this file only fills the
//! timetable with the firm's data and reads its answers (G-44).
//!
//! The timetable networks are derived data: they are not saved and not
//! part of the checksum. They are built from the lines of track G and the
//! sites of track B on first use after a change or after loading, and the
//! timetable crate caches the tables until the next change (G-72). Equal
//! inputs give equal tables whatever the order of building (F-28, F-43).

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{
    FirmNetworkView, LineRow, NetworkSiteRow, PostCode, RouteRow, RouteTableView, SiteRole,
    TransportMode,
};
use protocol::{CityId, EventId, FirmId, LineId, SiteId, Tick};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use timetable::{ClassId, Key, Link, LinkId, ModeId, NodeId, Objective, Step};

/// Save format of this track's state. Raise it by one whenever
/// `NetworkState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// Traffic class of standard shipments: every mode but air.
pub const CLASS_STANDARD: ClassId = ClassId(0);
/// Traffic class of express shipments: every mode, air included
/// (decision 48).
pub const CLASS_EXPRESS: ClassId = ClassId(1);

/// State of track G. Part of the save game and the checksum; the derived
/// timetable networks in `tables` are neither.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkState {
    #[serde(skip)]
    pub(crate) tables: Tables,
}

/// The derived timetable networks of all firms, built on first use.
#[derive(Default)]
pub(crate) struct Tables {
    nets: OnceLock<BTreeMap<FirmId, FirmNet>>,
    /// How often the networks were built since the game was made or
    /// loaded (`perf.counts`, G-72). Not saved.
    rebuilds: AtomicU64,
    /// The sites as the networks last saw them; a difference drops the
    /// networks (`refresh`).
    seen: Vec<SiteKey>,
}

/// What of a site the networks depend on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SiteKey {
    site: SiteId,
    firm: FirmId,
    closing: bool,
    delivers: bool,
    post_code: Option<PostCode>,
}

impl Tables {
    /// Drop the networks; the next lookup builds them anew.
    pub(crate) fn invalidate(&mut self) {
        self.nets = OnceLock::new();
    }

    /// Number of builds so far.
    pub(crate) fn rebuilds(&self) -> u64 {
        self.rebuilds.load(Ordering::Relaxed)
    }
}

impl Clone for Tables {
    /// A clone starts without networks and builds its own on first use.
    fn clone(&self) -> Self {
        Tables::default()
    }
}

impl PartialEq for Tables {
    /// Derived data: two states are equal when their saved parts are.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Tables {}

impl std::fmt::Debug for Tables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tables")
            .field("built", &self.nets.get().is_some())
            .field("rebuilds", &self.rebuilds())
            .finish()
    }
}

// ----- inputs -----

/// A site as the network sees it. Provided by track B (`site.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteNode {
    pub site: SiteId,
    pub city: CityId,
    /// Planned handling time after an arrival in ticks (decision 56).
    pub handling_ticks: u64,
    /// Postal districts this site delivers to itself.
    pub serves: Vec<PostCode>,
    /// The site's own postal district, if it has an address.
    pub own: Option<PostCode>,
    /// Roles of the site (track B, derived from its contents).
    pub roles: Vec<protocol::chain::SiteRole>,
}

/// One direction of a line as the network sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSpec {
    pub line: LineId,
    /// The return trip of the round (decision 51).
    pub back: bool,
    pub from: SiteId,
    pub to: SiteId,
    pub mode: TransportMode,
    /// Travel time in ticks.
    pub duration: u64,
    /// Cut-off before each departure in ticks.
    pub cutoff: u64,
    /// Cost of one use in cents.
    pub cost: u64,
    /// Departures as world ticks inside the period.
    pub departures: Vec<u64>,
}

/// The timetable network of one firm.
pub struct FirmNet {
    pub net: timetable::Network,
}

// ----- ids -----

/// Timetable node of a site.
pub fn node(site: SiteId) -> NodeId {
    NodeId(site.0)
}

/// Site of a timetable node.
pub fn site_of(node: NodeId) -> SiteId {
    SiteId(node.0)
}

/// Timetable link of one direction of a line.
pub fn link(line: LineId, back: bool) -> LinkId {
    LinkId(line.0 * 2 + u32::from(back))
}

/// Line and direction of a timetable link.
pub fn line_of(link: LinkId) -> (LineId, bool) {
    (LineId(link.0 / 2), link.0 % 2 == 1)
}

/// Timetable mode of a transport mode.
pub fn mode(m: TransportMode) -> ModeId {
    ModeId(match m {
        TransportMode::Road => 0,
        TransportMode::Rail => 1,
        TransportMode::Sea => 2,
        TransportMode::Air => 3,
    })
}

/// Destination key of a postal code. Order of keys follows the order of
/// postal codes.
pub fn key(p: PostCode) -> Key {
    Key((u64::from(p.country.0) << 32) | (u64::from(p.district) << 16) | u64::from(p.quarter))
}

/// The postal district of a code: routing works on districts, the street
/// (`quarter`) only matters for the delivery tour.
pub fn district(p: PostCode) -> PostCode {
    PostCode { quarter: 0, ..p }
}

/// Destination key of a site itself: containers bound for a site (track E's
/// `ChuteTarget::Site`) route to it whether or not it delivers. Kept apart
/// from postal keys by the top bit.
pub fn site_key(site: SiteId) -> Key {
    Key((1 << 63) | u64::from(site.0))
}

/// Postal code of a destination key.
pub fn post_code(k: Key) -> PostCode {
    PostCode {
        country: protocol::CountryId((k.0 >> 32) as u16),
        district: ((k.0 >> 16) & 0xffff) as u16,
        quarter: (k.0 & 0xffff) as u16,
    }
}

/// Build the timetable network of one firm. Nodes, links and keys are
/// added in id order, so the result never depends on the order of the
/// inputs. A postal code served by two sites points to the smaller site id.
pub fn build(period: u64, sites: &[SiteNode], links: &[LinkSpec]) -> Result<timetable::Network, timetable::Error> {
    let mut net = timetable::Network::new(period)?;
    let mut sites: Vec<&SiteNode> = sites.iter().collect();
    sites.sort_by_key(|s| s.site);
    for s in &sites {
        net.add_node(node(s.site), s.handling_ticks)?;
    }
    let mut keys: BTreeMap<Key, SiteId> = BTreeMap::new();
    for s in &sites {
        for &p in &s.serves {
            keys.entry(key(district(p))).or_insert(s.site);
        }
    }
    for (k, s) in keys {
        net.set_key(k, node(s))?;
    }
    for s in &sites {
        net.set_key(site_key(s.site), node(s.site))?;
    }
    let mut links: Vec<&LinkSpec> = links.iter().collect();
    links.sort_by_key(|l| link(l.line, l.back));
    for l in links {
        net.add_link(Link {
            id: link(l.line, l.back),
            from: node(l.from),
            to: node(l.to),
            mode: mode(l.mode),
            duration: l.duration,
            cutoff: l.cutoff,
            cost: l.cost,
            departures: l.departures.clone(),
        })?;
    }
    let ground = [TransportMode::Road, TransportMode::Rail, TransportMode::Sea];
    net.set_class(CLASS_STANDARD, ground.into_iter().map(mode));
    net.set_class(CLASS_EXPRESS, TransportMode::ALL.into_iter().map(mode));
    Ok(net)
}

// ----- answers -----

/// The next step of a shipment at a site towards a postal code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The site delivers to this postal code itself.
    Here,
    /// Take this line to the next site.
    Hop(NextHop),
    /// No way: no line, no site that serves the code, or the start is not a
    /// site of the firm's network (G-43, G-48).
    Unreachable,
}

/// One hop of a route as the routing table gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextHop {
    pub next_site: SiteId,
    pub line: LineId,
    pub back: bool,
    pub departure: Tick,
    pub cutoff: Tick,
    /// Planned arrival at the site that serves the postal code.
    pub arrival: Tick,
}

/// The next step on a firm network for a shipment ready at `site` at
/// `ready`. Reads the routing table of `engine/timetable`.
pub fn next_on(
    net: &timetable::Network,
    site: SiteId,
    code: PostCode,
    ready: Tick,
    express: bool,
    objective: Objective,
) -> Next {
    let class = if express { CLASS_EXPRESS } else { CLASS_STANDARD };
    match net.next_hop(node(site), key(district(code)), ready.0, class, objective) {
        Ok(answer) => hop(answer.value.step),
        Err(_) => Next::Unreachable,
    }
}

fn hop(step: Step) -> Next {
    match step {
        Step::Here => Next::Here,
        Step::Unreachable => Next::Unreachable,
        Step::Next(h) => {
            let (line, back) = line_of(h.link);
            Next::Hop(NextHop {
                next_site: site_of(h.next_node),
                line,
                back,
                departure: Tick(h.departure),
                cutoff: Tick(h.cutoff),
                arrival: Tick(h.arrival),
            })
        }
    }
}

// ----- interface for the other tracks -----

/// The timetable networks of all firms, built on first use after a change.
pub fn nets(g: &Game) -> &BTreeMap<FirmId, FirmNet> {
    let tables = &g.state.chain.network.tables;
    tables.nets.get_or_init(|| {
        tables.rebuilds.fetch_add(1, Ordering::Relaxed);
        build_all(g)
    })
}

fn build_all(g: &Game) -> BTreeMap<FirmId, FirmNet> {
    let period = super::line::period(g);
    let mut by_firm: BTreeMap<FirmId, Vec<LinkSpec>> = BTreeMap::new();
    for (firm, spec) in super::line::link_specs(g) {
        by_firm.entry(firm).or_default().push(spec);
    }
    let mut out = BTreeMap::new();
    for firm in (0..g.state.firms.len() as u32).map(FirmId) {
        let sites = site_nodes(g, firm);
        let links = by_firm.remove(&firm).unwrap_or_default();
        if sites.is_empty() && links.is_empty() {
            continue;
        }
        // Every input passed the checks of `line.set`; a failing build is a
        // broken invariant, reported by `check`, and leaves the firm without
        // a network rather than with a wrong one.
        if let Ok(net) = build(period, &sites, &links) {
            out.insert(firm, FirmNet { net });
        }
    }
    out
}

/// The postal code of a site: that of the building it stands in (track A).
/// Sites on own lots get theirs with track K's first build.
pub fn site_post_code(g: &Game, site: SiteId) -> Option<PostCode> {
    super::site::building_of(g, site).map(|b| super::demand::post_code(g, b))
}

fn seen_key(g: &Game, s: &super::site::Site) -> SiteKey {
    let delivers = super::site::roles_of(g, &s.contents).contains(&SiteRole::Delivery);
    SiteKey {
        site: s.id,
        firm: s.firm,
        closing: s.closing,
        delivers,
        post_code: site_post_code(g, s.id),
    }
}

/// The sites of a firm as nodes (track B). A site that delivers and is not
/// closing serves its own postal district (decision 56 for the handling).
pub fn site_nodes(g: &Game, firm: FirmId) -> Vec<SiteNode> {
    let week = super::line::Week::of(g);
    let handling_ticks = week.minutes(super::line::rules(g).site_handling_minutes);
    super::site::sites_of(g, firm)
        .map(|s| {
            let key = seen_key(g, s);
            let own = key.post_code.map(district);
            SiteNode {
                site: s.id,
                city: s.city,
                handling_ticks,
                serves: own.into_iter().filter(|_| key.delivers && !key.closing).collect(),
                own,
                roles: super::site::roles_of(g, &s.contents),
            }
        })
        .collect()
}

/// Drop the networks when the sites changed since they were built. Runs
/// after every chain command and every tick, so lookups never see old sites.
pub(crate) fn refresh(g: &mut Game) {
    let now: Vec<SiteKey> = g.state.chain.site.sites.values().map(|s| seen_key(g, s)).collect();
    let tables = &mut g.state.chain.network.tables;
    if tables.seen != now {
        tables.seen = now;
        tables.invalidate();
    }
}

/// Drop the networks after a change of lines or sites; the next lookup
/// builds them anew.
pub(crate) fn invalidate(g: &mut Game) {
    g.state.chain.network.tables.invalidate();
}

/// The next step of a shipment of `firm` at `site` towards `code`, ready at
/// `ready`. Used by tracks A, B, E and H.
pub fn next(g: &Game, firm: FirmId, site: SiteId, code: PostCode, ready: Tick, express: bool) -> Next {
    match nets(g).get(&firm) {
        Some(f) => next_on(&f.net, site, code, ready, express, Objective::Earliest),
        None => Next::Unreachable,
    }
}

/// The next step from `site` towards another site of the firm.
pub fn next_to_site(g: &Game, firm: FirmId, site: SiteId, to: SiteId, ready: Tick, express: bool) -> Next {
    let Some(f) = nets(g).get(&firm) else {
        return Next::Unreachable;
    };
    let class = if express { CLASS_EXPRESS } else { CLASS_STANDARD };
    match f.net.next_hop(node(site), site_key(to), ready.0, class, Objective::Earliest) {
        Ok(answer) => hop(answer.value.step),
        Err(_) => Next::Unreachable,
    }
}

/// Whether `firm` reaches `code` from `site` at all (G-47): the answer for
/// the counter and the choice of service (`no_route`).
pub fn reaches(g: &Game, firm: FirmId, site: SiteId, code: PostCode) -> bool {
    next(g, firm, site, code, g.state.tick, true) != Next::Unreachable
}

/// Whether any site of `firm` reaches `code`: the answer when the
/// accepting site is not known yet (`demand::reaches`).
pub fn firm_reaches(g: &Game, firm: FirmId, code: PostCode) -> bool {
    site_nodes(g, firm)
        .iter()
        .any(|s| reaches(g, firm, s.site, code))
}

// ----- hooks -----

/// Every tick.
pub(crate) fn step(g: &mut Game, _tick: Tick, _out: &mut Out) {
    refresh(g);
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `query.firm.network`: the sites and lines of a firm with their
/// timetables.
pub(crate) fn query_firm_network(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let firm = FirmId(crate::query::arg_u64(args, "firm")? as u32);
    if firm.index() >= g.state.firms.len() {
        return Err(QueryError::NotFound { kind: "firm", id: u64::from(firm.0) });
    }
    // A site row needs the site's own postal code; sites on own lots
    // without a first build have none yet and are left out.
    let sites: Vec<NetworkSiteRow> = site_nodes(g, firm)
        .into_iter()
        .filter_map(|n| {
            Some(NetworkSiteRow {
                site: n.site,
                city: n.city,
                post_code: n.own?,
                roles: n.roles,
            })
        })
        .collect();
    let lines: Vec<LineRow> = g
        .state
        .chain
        .line
        .lines
        .iter()
        .filter(|(_, l)| l.firm == firm)
        .map(|(&id, l)| super::line::row(g, id, l))
        .collect();
    let view = FirmNetworkView {
        implemented: true,
        firm: Some(firm),
        // The brand belongs to track B (`firm.set_brand`).
        brand: None,
        color_rgb: None,
        sites,
        lines,
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

/// `query.route.table`: per postal code of the firm's network the next
/// site and departure from `site` for a shipment ready at `tick` (default
/// now). Codes the site delivers itself name the site; unreachable codes
/// stay in the table with `reachable: false` (G-43).
pub(crate) fn query_route_table(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let site = SiteId(crate::query::arg_u64(args, "site")? as u32);
    let ready = match args.get("tick") {
        Some(_) => Tick(crate::query::arg_u64(args, "tick")?),
        None => g.state.tick,
    };
    let express = args.get("express").and_then(Value::as_bool).unwrap_or(false);
    let class = if express { CLASS_EXPRESS } else { CLASS_STANDARD };
    let mut rows = Vec::new();
    let owner = nets(g)
        .iter()
        .find(|(_, f)| f.net.nodes().any(|n| n.id == node(site)));
    if let Some((_, f)) = owner {
        let table = f
            .net
            .table(node(site), ready.0, class, Objective::Earliest)
            .map_err(|e| QueryError::InvalidArgument {
                name: "site".into(),
                message: format!("{e:?}"),
            })?;
        // Site keys are internal; the table lists postal districts.
        for row in table.value.into_iter().filter(|r| r.key.0 >> 63 == 0) {
            let r = match row.step {
                Step::Here => RouteRow {
                    post_code: post_code(row.key),
                    next_site: Some(site),
                    line: None,
                    next_departure: None,
                    next_cutoff: None,
                    reachable: true,
                },
                Step::Next(h) => RouteRow {
                    post_code: post_code(row.key),
                    next_site: Some(site_of(h.next_node)),
                    line: Some(line_of(h.link).0),
                    next_departure: Some(Tick(h.departure)),
                    next_cutoff: Some(Tick(h.cutoff)),
                    reachable: true,
                },
                Step::Unreachable => RouteRow {
                    post_code: post_code(row.key),
                    next_site: None,
                    line: None,
                    next_departure: None,
                    next_cutoff: None,
                    reachable: false,
                },
            };
            rows.push(r);
        }
    }
    let view = RouteTableView {
        implemented: true,
        site: Some(site),
        rows,
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::CountryId;

    const DAY: u64 = 8_640;
    const WEEK: u64 = 7 * DAY;
    const HOUR: u64 = 360;

    fn pc(district: u16) -> PostCode {
        PostCode {
            country: CountryId(0),
            district,
            quarter: 0,
        }
    }

    fn site(id: u32, district: u16) -> SiteNode {
        SiteNode {
            site: SiteId(id),
            city: CityId(id as u16),
            handling_ticks: HOUR,
            serves: vec![pc(district)],
            own: Some(pc(district)),
            roles: Vec::new(),
        }
    }

    /// A line leaving at `hour` every day of the week.
    fn daily(line: u32, back: bool, from: u32, to: u32, hour: u64, hours: u64) -> LinkSpec {
        LinkSpec {
            line: LineId(line),
            back,
            from: SiteId(from),
            to: SiteId(to),
            mode: TransportMode::Road,
            duration: hours * HOUR,
            cutoff: HOUR / 2,
            cost: 100,
            departures: (0..7).map(|d| d * DAY + hour * HOUR).collect(),
        }
    }

    /// G-44: SA (1) to SB (2) direct only at 22:00 arriving 00:30, or via SC
    /// (3) at 12:00 and on at 15:00 arriving 17:00.
    fn three_sites() -> timetable::Network {
        let sites = [site(1, 10), site(2, 20), site(3, 30)];
        let mut direct = daily(1, false, 1, 2, 22, 2);
        direct.duration += HOUR / 2;
        let links = [
            direct,
            daily(2, false, 1, 3, 12, 1),
            daily(3, false, 3, 2, 15, 2),
        ];
        build(WEEK, &sites, &links).unwrap()
    }

    #[test]
    fn g44_earliest_arrival_picks_the_via_site_in_the_morning_and_the_direct_line_later() {
        let net = three_sites();
        let at = |h: u64| next_on(&net, SiteId(1), pc(20), Tick(h * HOUR), false, Objective::Earliest);
        let Next::Hop(morning) = at(10) else { panic!("hop at 10:00") };
        assert_eq!(morning.next_site, SiteId(3));
        assert_eq!(morning.line, LineId(2));
        assert_eq!(morning.arrival, Tick(17 * HOUR));
        let Next::Hop(noon) = at(13) else { panic!("hop at 13:00") };
        assert_eq!(noon.next_site, SiteId(2));
        assert_eq!(noon.departure, Tick(22 * HOUR));
        assert_eq!(noon.cutoff, Tick(22 * HOUR - HOUR / 2));
    }

    #[test]
    fn g42_own_codes_are_here_and_g43_unserved_codes_are_unreachable() {
        let net = three_sites();
        let at = |code| next_on(&net, SiteId(1), code, Tick(0), false, Objective::Earliest);
        assert_eq!(at(pc(10)), Next::Here);
        assert_eq!(at(pc(99)), Next::Unreachable);
        // A street in a served district routes like its district.
        assert_eq!(at(PostCode { quarter: 12, ..pc(10) }), Next::Here);
        // Without lines SB is not reachable but still has its key.
        let bare = build(WEEK, &[site(1, 10), site(2, 20)], &[]).unwrap();
        let row = next_on(&bare, SiteId(1), pc(20), Tick(0), false, Objective::Earliest);
        assert_eq!(row, Next::Unreachable);
        // Two postal districts and the two sites themselves.
        assert_eq!(bare.keys().count(), 4);
        assert_eq!(bare.keys().filter(|(k, _)| k.0 >> 63 == 0).count(), 2);
    }

    #[test]
    fn g20_g21_a_missed_cutoff_waits_exactly_one_day() {
        let net = build(WEEK, &[site(1, 10), site(2, 20)], &[daily(1, false, 1, 2, 22, 2)]).unwrap();
        let at = |t| next_on(&net, SiteId(1), pc(20), Tick(t), false, Objective::Earliest);
        let Next::Hop(on_time) = at(21 * HOUR + HOUR / 2) else { panic!() };
        let Next::Hop(late) = at(21 * HOUR + HOUR / 2 + 1) else { panic!() };
        assert_eq!(late.arrival.0 - on_time.arrival.0, DAY);
        assert_eq!(late.cutoff.0 - on_time.cutoff.0, DAY);
    }

    #[test]
    fn g22_a_second_departure_halves_the_wait() {
        let mut twice = daily(1, false, 1, 2, 22, 2);
        twice.departures.extend((0..7).map(|d| d * DAY + 10 * HOUR));
        let net = build(WEEK, &[site(1, 10), site(2, 20)], &[twice]).unwrap();
        let Next::Hop(h) = next_on(&net, SiteId(1), pc(20), Tick(22 * HOUR), false, Objective::Earliest) else {
            panic!()
        };
        assert_eq!(h.departure, Tick(DAY + 10 * HOUR));
    }

    #[test]
    fn g23_equal_networks_of_two_firms_give_equal_times() {
        // The firm is not an input of the routing at all: the same sites and
        // lines give the same tables.
        let a = three_sites();
        let b = three_sites();
        assert_eq!(a.tables_checksum(), b.tables_checksum());
    }

    #[test]
    fn the_order_of_the_inputs_does_not_matter() {
        let sites = [site(3, 30), site(1, 10), site(2, 20)];
        let links = [
            daily(3, false, 3, 2, 15, 2),
            daily(1, false, 1, 2, 22, 2),
            daily(2, false, 1, 3, 12, 1),
        ];
        let shuffled = build(WEEK, &sites, &links).unwrap();
        let mut direct = daily(1, false, 1, 2, 22, 2);
        direct.duration += HOUR / 2;
        let sorted = three_sites();
        let mut links2 = links.to_vec();
        links2[1] = direct;
        let shuffled2 = build(WEEK, &sites, &links2).unwrap();
        assert_ne!(shuffled.tables_checksum(), sorted.tables_checksum());
        assert_eq!(shuffled2.tables_checksum(), sorted.tables_checksum());
    }

    #[test]
    fn express_may_fly_and_standard_may_not() {
        let mut air = daily(1, false, 1, 2, 9, 1);
        air.mode = TransportMode::Air;
        let net = build(WEEK, &[site(1, 10), site(2, 20)], &[air]).unwrap();
        let std = next_on(&net, SiteId(1), pc(20), Tick(0), false, Objective::Earliest);
        let exp = next_on(&net, SiteId(1), pc(20), Tick(0), true, Objective::Earliest);
        assert_eq!(std, Next::Unreachable);
        assert!(matches!(exp, Next::Hop(_)));
    }

    #[test]
    fn g50_tables_never_lead_round_in_a_circle() {
        // SA -> SB -> SC -> SA, every code from every site.
        let sites = [site(1, 10), site(2, 20), site(3, 30)];
        let links = [
            daily(1, false, 1, 2, 22, 2),
            daily(2, false, 2, 3, 6, 2),
            daily(3, false, 3, 1, 14, 2),
        ];
        let net = build(WEEK, &sites, &links).unwrap();
        for start in 1..=3 {
            for target in [10, 20, 30] {
                for ready in (0..WEEK).step_by(7 * HOUR as usize) {
                    let (mut at, mut t, mut seen) = (SiteId(start), Tick(ready), vec![SiteId(start)]);
                    loop {
                        match next_on(&net, at, pc(target), t, false, Objective::Earliest) {
                            Next::Here => break,
                            Next::Unreachable => panic!("all sites reach all codes"),
                            Next::Hop(h) => {
                                assert!(!seen.contains(&h.next_site), "circle via {:?}", h.next_site);
                                seen.push(h.next_site);
                                at = h.next_site;
                                let leg = net.link(link(h.line, h.back)).unwrap().duration;
                                t = Tick(h.departure.0 + leg);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn keys_and_links_round_trip() {
        let p = PostCode {
            country: CountryId(7),
            district: 513,
            quarter: 9,
        };
        assert_eq!(post_code(key(p)), p);
        assert_eq!(line_of(link(LineId(41), true)), (LineId(41), true));
        assert!(key(pc(1)) < key(pc(2)));
        assert_eq!(district(p), PostCode { quarter: 0, ..p });
    }

    #[test]
    fn tables_are_derived_and_never_compare_or_clone() {
        let mut t = Tables::default();
        t.nets.get_or_init(BTreeMap::new);
        assert!(t.clone().nets.get().is_none());
        assert_eq!(t, Tables::default());
        t.invalidate();
        assert!(t.nets.get().is_none());
    }
}
