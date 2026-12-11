//! The shipment chain (Sendungskette) in the simulation: one module per
//! track (Spur) of the parallel plan in `docs/specs/sendungskette.md`.
//!
//! This file is the only hook of the chain into the game. `game.rs` calls
//! `world_generated` (new game), `apply` (every chain command), `step`
//! (every tick) and `start_day` (day change); `query.rs` sends every chain
//! query to `query`; `invariants.rs` calls `invariants`. A track fills only
//! the bodies in its own file; the names, fields and owners of commands,
//! events and queries are the contract of track 0 (`protocol::chain::OWNERS`).
//! A missing name is added by the thread of track 0.
//!
//! Interfaces between the tracks (each provided by the named track, used by
//! the others; the signatures are added by the provider in its own file and
//! listed here):
//!
//! - Create a shipment, and move it to another place with a station in its
//!   trace and the event of that station: the only code that changes
//!   `Parcel::at` (A, `parcel.rs`; used by B, C, E, G, H, I).
//! - Put a shipment into a store, container or vehicle with a check of the
//!   free space (A with the capacities from B, C, E).
//! - Read a site with its roles, store and posts (B, `site.rs`; used by C,
//!   E, G, H, K, O).
//! - Ask the route of a shipment at a site: next site, next departure
//!   (G, `network.rs`; used by A, B, E, H).
//! - Book money between two accounts: `crate::game::Game::book` (track 0;
//!   ledger or citizens' wealth, event `money.transferred`).
//! - Found a firm while the game runs: `Game::found_firm` (track 0; used by O).
//! - A citizen arrived at a building: `citizen_arrived` below (track 0 calls
//!   it from the daily plan; A, B and C fill it in their files).
//! - A wound-up firm can no longer act: `insolvency::is_liquidated` (O);
//!   `Game::try_apply` refuses its commands with `command.firm_liquidated`.
//! - Names added in addendum 1 that have no body yet are dispatched to
//!   `not_implemented` and `stub` here; the owner moves the line into its
//!   own file when it fills the body.
//! - Ask whether a post is staffed now (B, `staff.rs`; used by C, E, H).
//! - Customs (`crate::customs`) and licences (`crate::license`) are joined by
//!   H in `border.rs`.
//! - Test worlds and test states: `testkit` (feature `testkit`); each track
//!   adds its own `testkit` functions in its own file.
//!
//! Rules: no floating point numbers, no `HashMap` in a state, no text for
//! players in code (keys in `locales/*/chain_<track>.ftl`), game values in
//! `content/` and `balance/`.

pub mod border;
pub mod build;
pub mod contract;
pub mod counter;
pub mod delivery;
pub mod demand;
pub mod handover;
pub mod insolvency;
pub mod line;
pub mod network;
pub mod parcel;
pub mod site;
pub mod sorting;
pub mod staff;
pub mod state_post;
pub mod terminal;
#[cfg(feature = "testkit")]
pub mod testkit;
pub mod tour;
pub mod units;
pub mod voyage;

use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{
    AuctionListView, CitizenContactsView, ContractInfoView,
    FirmTrustView,
};
use protocol::{
    BuildingId, Cause, Cents, CitizenId, Command, Event, EventId, FirmId, Reject, RejectCode, Tick,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Events a part of the chain emits, with their causes. The game gives
/// them ids and ticks.
pub type Out = Vec<(Cause, Event)>;

/// Context of one chain command.
pub struct Cx {
    pub tick: Tick,
    /// The firm that sent the command.
    pub firm: FirmId,
    /// Cause of every event of the command.
    pub cause: Cause,
    pub out: Out,
}

impl Cx {
    /// Emit an event caused by the command.
    pub fn emit(&mut self, event: Event) {
        self.out.push((self.cause.clone(), event));
    }
}

/// Sum of the save formats of all tracks; part of `SAVE_FORMAT_VERSION`.
pub const FORMAT_VERSION: u16 = parcel::FORMAT
    + demand::FORMAT
    + site::FORMAT
    + counter::FORMAT
    + staff::FORMAT
    + tour::FORMAT
    + delivery::FORMAT
    + sorting::FORMAT
    + units::FORMAT
    + line::FORMAT
    + network::FORMAT
    + terminal::FORMAT
    + voyage::FORMAT
    + border::FORMAT
    + contract::FORMAT
    + handover::FORMAT
    + insolvency::FORMAT
    + build::FORMAT
    + state_post::FORMAT;

/// State of the whole chain: one field per track. A track changes only its
/// own state type.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainState {
    pub parcel: parcel::ParcelState,
    pub demand: demand::DemandState,
    pub site: site::SiteState,
    pub counter: counter::CounterState,
    pub staff: staff::StaffState,
    pub tour: tour::TourState,
    pub delivery: delivery::DeliveryState,
    pub sorting: sorting::SortingState,
    pub units: units::UnitsState,
    pub line: line::LineState,
    pub network: network::NetworkState,
    pub terminal: terminal::TerminalState,
    pub voyage: voyage::VoyageState,
    pub border: border::BorderState,
    pub contract: contract::ContractState,
    pub handover: handover::HandoverState,
    pub insolvency: insolvency::InsolvencyState,
    pub build: build::BuildState,
    pub state_post: state_post::StatePostState,
}

/// Rejection of a command whose body is not filled yet.
pub(crate) fn not_implemented() -> Reject {
    Reject::new(RejectCode::NotImplemented)
}

/// Answer of a query whose body is not filled yet: the empty fixed
/// structure with `implemented: false`, after checking the id arguments.
pub(crate) fn stub<T: Default + Serialize>(
    args: &Value,
    ids: &[&str],
) -> Result<Value, QueryError> {
    for name in ids {
        crate::query::arg_u64(args, name)?;
    }
    Ok(serde_json::to_value(T::default()).expect("views serialize"))
}

pub(crate) use insolvency::is_liquidated;

/// Penalties of a contract offer (`contract.offer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Penalties {
    pub late: Cents,
    pub lost: Cents,
    pub damaged: Cents,
}

/// Once when a new world is generated (contacts, state posts).
pub(crate) fn world_generated(g: &mut Game, out: &mut Out) {
    demand::world_generated(g, out);
    state_post::world_generated(g, out);
}

/// A citizen arrived at a building (home, work or a shop): pick up and
/// hand in shipments, counter queue, delivery to a person at home.
pub(crate) fn citizen_arrived(
    g: &mut Game,
    citizen: CitizenId,
    at: BuildingId,
    _tick: Tick,
    out: &mut Out,
) {
    counter::citizen_arrived(g, citizen, at, out);
}

/// Execute a chain command. Returns the events with their causes.
pub(crate) fn apply(
    g: &mut Game,
    firm: FirmId,
    cause: Cause,
    command: &Command,
) -> Result<Out, Reject> {
    let mut cx = Cx {
        tick: g.state.tick,
        firm,
        cause,
        out: Vec::new(),
    };
    let cx = &mut cx;
    let done = match command {
        Command::BuildWall {
            on,
            floor,
            from,
            to,
            kind,
        } => build::cmd_build_wall(g, cx, *on, *floor, *from, *to, kind),
        Command::BuildRemoveWall { wall } => build::cmd_build_remove_wall(g, cx, *wall),
        Command::BuildRoomKind { room, kind } => build::cmd_build_room_kind(g, cx, *room, kind),
        Command::BuildOpening { wall, at_m, kind } => {
            build::cmd_build_opening(g, cx, *wall, *at_m, kind)
        }
        Command::BuildFloor { site } => build::cmd_build_floor(g, cx, *site),
        Command::BuildYard { on, rect, kind } => build::cmd_build_yard(g, cx, *on, *rect, kind),
        Command::BuildFloorHeight {
            site,
            floor,
            height_m,
        } => build::cmd_build_floor_height(g, cx, *site, *floor, *height_m),
        Command::SiteAutoFit { site, room } => build::cmd_site_auto_fit(g, cx, *site, *room),
        Command::SiteRent { building, kind } => site::cmd_site_rent(g, cx, *building, *kind),
        Command::SiteClose { site } => site::cmd_site_close(g, cx, *site),
        Command::RouteSet { tour, stops } => tour::cmd_route_set(g, cx, *tour, stops),
        Command::LineSet {
            line,
            from,
            to,
            mode,
            departures,
            cutoff_minutes,
            vehicle,
            driver,
        } => line::cmd_line_set(
            g,
            cx,
            *line,
            *from,
            *to,
            *mode,
            departures,
            *cutoff_minutes,
            *vehicle,
            *driver,
        ),
        Command::LineRemove { line } => line::cmd_line_remove(g, cx, *line),
        Command::SortplanSet { site, chutes } => sorting::cmd_sortplan_set(g, cx, *site, chutes),
        Command::SlotBook {
            mode,
            voyage,
            slots,
        } => voyage::cmd_slot_book(g, cx, *mode, *voyage, *slots),
        Command::ContractOffer {
            leg,
            window,
            unit,
            parcels,
            payment,
            penalty_late,
            penalty_lost,
            penalty_damaged,
        } => contract::cmd_contract_offer(
            g,
            cx,
            *leg,
            *window,
            *unit,
            *parcels,
            *payment,
            Penalties {
                late: *penalty_late,
                lost: *penalty_lost,
                damaged: *penalty_damaged,
            },
        ),
        Command::ContractAccept { contract } => contract::cmd_contract_accept(g, cx, *contract),
        Command::HandoverAgree {
            partner,
            rate,
            penalty_lost,
            penalty_late,
            notice_days,
        } => handover::cmd_handover_agree(
            g,
            cx,
            *partner,
            *rate,
            *penalty_lost,
            *penalty_late,
            *notice_days,
        ),
        Command::StaffHire { site, count } => staff::cmd_staff_hire(g, cx, *site, *count),
        Command::GridPlace {
            site,
            part,
            at,
            quarter_turns,
        } => build::cmd_grid_place(g, cx, *site, part, *at, *quarter_turns),
        Command::GridRemove { site, part } => build::cmd_grid_remove(g, cx, *site, *part),
        Command::GridRotate { site, part } => build::cmd_grid_rotate(g, cx, *site, *part),
        Command::GridMove { site, part, to } => build::cmd_grid_move(g, cx, *site, *part, *to),
        Command::GridDrawLine {
            site,
            part,
            from,
            to,
        } => build::cmd_grid_draw_line(g, cx, *site, part, *from, *to),
        Command::GridApplyBlueprint {
            site,
            blueprint,
            at,
            quarter_turns,
        } => build::cmd_grid_apply_blueprint(g, cx, *site, blueprint, *at, *quarter_turns),
        Command::FirmSetBrand { style, color_rgb } => {
            site::cmd_firm_set_brand(g, cx, *style, *color_rgb)
        }
        Command::SiteSetPaint { site, scope } => build::cmd_site_set_paint(g, cx, *site, *scope),
        Command::SiteSaveTemplate { site, name } => {
            build::cmd_site_save_template(g, cx, *site, name)
        }
        Command::BuildConfirm { on } => build::cmd_build_confirm(g, cx, *on),
        Command::BuildCancel { on } => build::cmd_build_cancel(g, cx, *on),
        Command::SiteSetHours { site, hours } => site::cmd_site_set_hours(g, cx, *site, hours),
        Command::BuildRemoveOpening { site, opening } => {
            build::cmd_build_remove_opening(g, cx, *site, *opening)
        }
        Command::BuildRemoveYard { site, yard } => build::cmd_build_remove_yard(g, cx, *site, *yard),
        Command::BuildRemoveFloor { site } => build::cmd_build_remove_floor(g, cx, *site),
        Command::TemplateDelete { template } => build::cmd_template_delete(g, cx, *template),
        Command::TemplateApply {
            on,
            template,
            at,
            quarter_turns,
            mirror,
        } => build::cmd_template_apply(g, cx, *on, *template, *at, *quarter_turns, *mirror),
        // addendum 1 without a body yet (contract.withdraw, handover.cancel,
        // handover.allow_postage, auction.bid); the four commands of the game itself
        // never come here
        _ => Err(not_implemented()),
    };
    if done.is_ok() {
        // Sites may have changed: the line networks of track G follow.
        network::refresh(g);
    }
    done.map(|()| std::mem::take(&mut cx.out))
}

/// Every tick, in the order of the tracks.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    parcel::step(g, tick, out);
    demand::step(g, tick, out);
    site::step(g, tick, out);
    counter::step(g, tick, out);
    staff::step(g, tick, out);
    tour::step(g, tick, out);
    delivery::step(g, tick, out);
    sorting::step(g, tick, out);
    units::step(g, tick, out);
    line::step(g, tick, out);
    network::step(g, tick, out);
    terminal::step(g, tick, out);
    voyage::step(g, tick, out);
    border::step(g, tick, out);
    contract::step(g, tick, out);
    handover::step(g, tick, out);
    insolvency::step(g, tick, out);
    build::step(g, tick, out);
    state_post::step(g, tick, out);
}

/// At the start of each day.
pub(crate) fn start_day(g: &mut Game, tick: Tick, day_event: EventId, out: &mut Out) {
    parcel::start_day(g, tick, day_event, out);
    demand::start_day(g, tick, day_event, out);
    site::start_day(g, tick, day_event, out);
    counter::start_day(g, tick, day_event, out);
    staff::start_day(g, tick, day_event, out);
    tour::start_day(g, tick, day_event, out);
    delivery::start_day(g, tick, day_event, out);
    sorting::start_day(g, tick, day_event, out);
    units::start_day(g, tick, day_event, out);
    line::start_day(g, tick, day_event, out);
    network::start_day(g, tick, day_event, out);
    terminal::start_day(g, tick, day_event, out);
    voyage::start_day(g, tick, day_event, out);
    border::start_day(g, tick, day_event, out);
    contract::start_day(g, tick, day_event, out);
    handover::start_day(g, tick, day_event, out);
    insolvency::start_day(g, tick, day_event, out);
    build::start_day(g, tick, day_event, out);
    state_post::start_day(g, tick, day_event, out);
}

/// Self-checks of all tracks.
pub(crate) fn invariants(g: &Game, out: &mut Vec<InvariantViolation>) {
    parcel::check(g, out);
    demand::check(g, out);
    site::check(g, out);
    counter::check(g, out);
    staff::check(g, out);
    tour::check(g, out);
    delivery::check(g, out);
    sorting::check(g, out);
    units::check(g, out);
    line::check(g, out);
    network::check(g, out);
    terminal::check(g, out);
    voyage::check(g, out);
    border::check(g, out);
    contract::check(g, out);
    handover::check(g, out);
    insolvency::check(g, out);
    build::check(g, out);
    state_post::check(g, out);
}

/// A chain query (`protocol::chain::is_chain_query`). Queries that only the
/// firm itself may ask are refused for another viewer when they name the
/// firm; queries by site, tour or unit check the owner in their body.
pub(crate) fn query(
    g: &Game,
    name: &str,
    viewer: Option<FirmId>,
    args: &Value,
) -> Result<Value, QueryError> {
    if let Some(owner) = protocol::chain::owner(name)
        && !owner.public
        && let (Some(v), Some(firm)) = (viewer, args.get("firm").and_then(Value::as_u64))
        && u64::from(v.0) != firm
    {
        return Err(QueryError::NotVisible(v.0));
    }
    match name {
        "parcel.trace" => parcel::query_parcel_trace(g, args),
        "parcel.list" => parcel::query_parcel_list(g, args),
        "citizen.parcels" => parcel::query_citizen_parcels(g, args),
        "chain.stats" => parcel::query_chain_stats(g, args),
        "site.info" => site::query_site_info(g, args),
        "site.sortplan" => sorting::query_site_sortplan(g, args),
        "firm.network" => network::query_firm_network(g, args),
        "route.table" => network::query_route_table(g, args),
        "tour.info" => tour::query_tour_info(g, args),
        "unit.info" => units::query_unit_info(g, args),
        "voyage.list" => voyage::query_voyage_list(g, args),
        "contract.list" => contract::query_contract_list(g, args),
        "firm.agreements" => handover::query_firm_agreements(g, args),
        "firm.profile" => state_post::query_firm_profile(g, args),
        "site.check" => build::query_site_check(g, args),
        "build.preview" => build::query_build_preview(g, args),
        // addendum 1 without a body yet; the owner moves the line
        "line.info" => line::query_line_info(g, args),
        "citizen.contacts" => stub::<CitizenContactsView>(args, &["citizen"]),
        "contract.info" => stub::<ContractInfoView>(args, &["contract"]),
        "firm.trust" => stub::<FirmTrustView>(args, &["firm"]),
        "build.plan" => build::query_build_plan(g, args),
        "template.list" => build::query_template_list(g, args),
        "blueprint.site" => build::query_blueprint_site(g, args),
        "auction.list" => stub::<AuctionListView>(args, &[]),
        other => Err(QueryError::Unknown(other.to_string())),
    }
}
