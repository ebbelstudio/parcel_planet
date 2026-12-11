//! Data types of the shipment chain (Sendungskette): the shipment, its
//! places and states, the values commands and events of the chain carry, the
//! fixed answers of the chain queries and the owner table that tells which
//! track (Spur) of the parallel plan fills which name.
//!
//! Spec: `docs/specs/sendungskette.md`. Contract written by track 0; the
//! tracks A to O fill the bodies in `crates/sim/src/chain/` and never change
//! this file's names. A missing name is added by the thread of track 0.
//!
//! No floating point numbers: money is `Cents`, lengths carry their unit in
//! the field name (`_m`, `_dm`), times are ticks or carry their unit.

use crate::event::Cause;
use crate::ids::*;
use crate::units::{Cents, Tick};
use serde::{Deserialize, Serialize};

// ----- places and parties -----

/// Postal code of an address: country, postal district, quarter.
/// Sorted by country, then district, then quarter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PostCode {
    pub country: CountryId,
    pub district: u16,
    pub quarter: u16,
}

/// Who sends or receives a shipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartyKind {
    /// A citizen at home.
    Citizen(CitizenId),
    /// A business (shop, online trader, factory, wholesaler).
    Business,
    /// An authority, bank or other institution.
    Authority,
}

/// Sender or recipient: who, at which address (always a building, never a
/// free text) and with which postal code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Party {
    pub kind: PartyKind,
    pub address: BuildingId,
    pub post_code: PostCode,
}

/// Where a shipment is. A shipment is always at exactly one place; there is
/// no "nowhere".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Carried or kept by a citizen.
    Citizen(CitizenId),
    /// In the store (shelves, locker, mailbox) of a site.
    Store(SiteId),
    /// On a part of a site's facilities (counter, belt, chute);
    /// `offset_dm` along a belt from its start, 0 for other parts.
    Part {
        site: SiteId,
        part: PartNo,
        #[serde(default)]
        offset_dm: u16,
    },
    /// In a container.
    Unit(UnitId),
    /// In the cargo space of a vehicle.
    Vehicle(VehicleId),
    /// On the doorstep of a building.
    Doorstep(BuildingId),
    /// In the house mailbox of a building.
    HouseMailbox(BuildingId),
    /// Stolen: with the thief, out of reach (state `lost`).
    Thief,
}

impl Place {
    /// All kinds of place, as their JSON names.
    pub const KINDS: [&'static str; 8] = [
        "citizen",
        "store",
        "part",
        "unit",
        "vehicle",
        "doorstep",
        "house_mailbox",
        "thief",
    ];
}

// ----- the shipment -----

/// State of a shipment. Every change is an event with a cause
/// (`STATE_EVENTS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParcelStatus {
    Created,
    Accepted,
    InTransit,
    AtCustoms,
    OutForDelivery,
    Delivered,
    Returned,
    Lost,
    Seized,
}

impl ParcelStatus {
    pub const ALL: [ParcelStatus; 9] = [
        ParcelStatus::Created,
        ParcelStatus::Accepted,
        ParcelStatus::InTransit,
        ParcelStatus::AtCustoms,
        ParcelStatus::OutForDelivery,
        ParcelStatus::Delivered,
        ParcelStatus::Returned,
        ParcelStatus::Lost,
        ParcelStatus::Seized,
    ];
}

/// Why a shipment exists. Nothing is sent by chance.
///
/// Keith, 10.12.2026 (open question 1 of the acceptance criteria): seven
/// reasons; dunning letters count as invoices, election papers as notices,
/// supplies as restock, and there is no reason "contract".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Occasion {
    /// A citizen ordered from this merchant.
    Order { merchant: BuildingId },
    /// Return of an earlier shipment to its merchant.
    Return { original: ParcelId },
    /// A present for a contact.
    Gift,
    /// A private letter to a contact.
    PrivateMail,
    /// Invoice or dunning letter of a firm, bank or authority.
    Invoice,
    /// Official notice, election papers.
    Notice,
    /// Restock or supplies of a merchant.
    Restock { merchant: BuildingId },
}

impl Occasion {
    pub const KINDS: [&'static str; 7] = [
        "order",
        "return",
        "gift",
        "private_mail",
        "invoice",
        "notice",
        "restock",
    ];
}

/// The label on a shipment. It decides how often scanners fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    Printed,
    Handwritten,
    Damaged,
}

impl Label {
    pub const ALL: [Label; 3] = [Label::Printed, Label::Handwritten, Label::Damaged];
}

/// Condition of the goods inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Intact,
    Damaged,
    Spoiled,
}

impl Condition {
    pub const ALL: [Condition; 3] = [Condition::Intact, Condition::Damaged, Condition::Spoiled];
}

/// The route of a shipment as far as it is known: next site and the cut-off
/// there for the next departure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub next_site: Option<SiteId>,
    pub next_cutoff: Option<Tick>,
}

/// One station of a shipment: when, where, who had it and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Station {
    pub tick: Tick,
    pub at: Place,
    pub carrier: FirmId,
    pub cause: Cause,
}

/// A letter or a parcel (fields as in the table "Die Sendung").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parcel {
    pub id: ParcelId,
    pub tier: ParcelTierId,
    pub add_ons: Vec<AddOnId>,
    pub sender: Party,
    pub recipient: Party,
    pub cause: Occasion,
    pub label: Label,
    /// Firm that accepted the shipment and is liable to the sender.
    pub service: FirmId,
    /// Firm that has the shipment now.
    pub carrier: FirmId,
    pub at: Place,
    pub route: Route,
    pub condition: Condition,
    pub trace: Vec<Station>,
    pub state: ParcelStatus,
}

// ----- sites, containers, sorting, transport -----

/// What a site can do, derived from its rooms and parts.
///
/// Decision of track 0 (open question 2): the six roles of the table
/// "Rollen aus dem Inhalt".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteRole {
    Acceptance,
    Sorting,
    Delivery,
    Transshipment,
    Fleet,
    Letters,
}

impl SiteRole {
    pub const ALL: [SiteRole; 6] = [
        SiteRole::Acceptance,
        SiteRole::Sorting,
        SiteRole::Delivery,
        SiteRole::Transshipment,
        SiteRole::Fleet,
        SiteRole::Letters,
    ];
}

/// State of a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitStatus {
    Open,
    Closed,
    Loaded,
    Empty,
}

impl UnitStatus {
    pub const ALL: [UnitStatus; 4] = [
        UnitStatus::Open,
        UnitStatus::Closed,
        UnitStatus::Loaded,
        UnitStatus::Empty,
    ];
}

/// Destination of a chute in a sorting plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChuteTarget {
    /// A delivery district of this site.
    District(u16),
    /// Another site of the firm.
    Site(SiteId),
    /// A destination country.
    Country(CountryId),
    /// Everything else: second round or the next site that sorts finer.
    Rest,
}

impl ChuteTarget {
    pub const KINDS: [&'static str; 4] = ["district", "site", "country", "rest"];
}

/// One chute of a sorting plan with its destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChuteAssignment {
    pub chute: ChuteId,
    pub target: ChuteTarget,
}

/// Way of transport between sites and countries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportMode {
    Road,
    Rail,
    Sea,
    Air,
}

impl TransportMode {
    pub const ALL: [TransportMode; 4] = [
        TransportMode::Road,
        TransportMode::Rail,
        TransportMode::Sea,
        TransportMode::Air,
    ];
}

/// How a shipment reached its recipient (cases of the table "Zustellung").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryKind {
    /// Letter into the house mailbox, without ringing.
    HouseMailbox,
    /// Parcel handed over at the door.
    HandedOver,
    /// Nobody at home: parcel put on the doorstep.
    Doorstep,
    /// Valuable, nobody at home: back to the service's nearest counter.
    BackToCounter,
    /// Business with a ramp.
    Ramp,
    /// Chosen locker or counter; the recipient picks it up.
    PickupPoint,
}

impl DeliveryKind {
    pub const ALL: [DeliveryKind; 6] = [
        DeliveryKind::HouseMailbox,
        DeliveryKind::HandedOver,
        DeliveryKind::Doorstep,
        DeliveryKind::BackToCounter,
        DeliveryKind::Ramp,
        DeliveryKind::PickupPoint,
    ];
}

/// Why an acceptance point turned a shipment away
/// (`parcel.accept.rejected`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcceptRefusal {
    /// The store of the acceptance point is full.
    StoreFull,
    /// The service has no route and no agreement to the destination.
    NoRoute,
    /// The street mailbox is full.
    MailboxFull,
    /// No free compartment of this size in the locker.
    LockerFull,
    /// A mailbox takes letters only.
    LettersOnly,
    /// The acceptance point is closed now.
    Closed,
    /// The sender cannot pay the postage.
    CannotPay,
    /// The customer waited too long and left the queue.
    QueueLeft,
    /// This shipment can only be handed in at a staffed counter.
    CounterOnly,
}

impl AcceptRefusal {
    pub const ALL: [AcceptRefusal; 9] = [
        AcceptRefusal::StoreFull,
        AcceptRefusal::NoRoute,
        AcceptRefusal::MailboxFull,
        AcceptRefusal::LockerFull,
        AcceptRefusal::LettersOnly,
        AcceptRefusal::Closed,
        AcceptRefusal::CannotPay,
        AcceptRefusal::QueueLeft,
        AcceptRefusal::CounterOnly,
    ];

    /// Text key, e.g. `chain-b-refusal-store-full`.
    pub fn text_key(self) -> String {
        text_key("chain-b-refusal-", self)
    }
}

/// Findings of the building check, each with a fixed code and text key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildFinding {
    /// A room without a door.
    RoomNoDoor,
    /// A post that staff cannot reach.
    PostNoPath,
    /// A dock gate without a drive outside.
    DockNoAccess,
    /// A part in a room kind that does not allow it.
    PartWrongRoom,
}

impl BuildFinding {
    pub const ALL: [BuildFinding; 4] = [
        BuildFinding::RoomNoDoor,
        BuildFinding::PostNoPath,
        BuildFinding::DockNoAccess,
        BuildFinding::PartWrongRoom,
    ];

    /// Fixed code, e.g. `room_no_door`.
    pub fn code(self) -> String {
        snake(self)
    }

    /// Text key, e.g. `chain-k-finding-room-no-door`.
    pub fn text_key(self) -> String {
        text_key("chain-k-finding-", self)
    }
}

/// Why a citizen's loyalty to a firm changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoyaltyReason {
    /// Arrived faster than expected.
    Fast,
    /// Arrived later than expected.
    Late,
    /// Arrived damaged or spoiled.
    Damaged,
    /// Left on the doorstep.
    Doorstep,
    /// Stolen from the doorstep.
    Stolen,
    /// Waited too long at a counter and left.
    QueueLeft,
}

impl LoyaltyReason {
    pub const ALL: [LoyaltyReason; 6] = [
        LoyaltyReason::Fast,
        LoyaltyReason::Late,
        LoyaltyReason::Damaged,
        LoyaltyReason::Doorstep,
        LoyaltyReason::Stolen,
        LoyaltyReason::QueueLeft,
    ];

    /// Text key, e.g. `chain-c-loyalty-late`.
    pub fn text_key(self) -> String {
        text_key("chain-c-loyalty-", self)
    }
}

/// What a vehicle, ship or train a container goes into or comes out of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Conveyance {
    Vehicle(VehicleId),
    Voyage(VoyageId),
}

// ----- values of the commands -----

/// A point of the 1 m building grid of a site, in whole metres east and
/// north of the site's origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GridPoint {
    pub x_m: i32,
    pub y_m: i32,
}

/// A cell of a site's part grid: whole metres and the level (2.5 m each)
/// inside the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PartCell {
    pub x_m: i32,
    pub y_m: i32,
    pub floor: FloorNo,
    pub level: u8,
}

/// What is built on: an own site, or a lot that becomes a site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildOn {
    Site(SiteId),
    Lot(LotId),
}

/// What a firm rents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RentKind {
    /// A counter in a kiosk or shop; the operator's staff serve, the firm
    /// pays a commission per shipment.
    Counter,
    /// A whole empty shop (ground floor only) as an own post shop.
    Shop,
    /// A pitch in the street for a mailbox or a locker, rented from the
    /// city (Entscheidung 12).
    Pitch,
}

/// A shift of a post: start in local minutes after midnight, length in
/// minutes and the weekdays as bits (bit 0 = first day of the week).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Shift {
    pub start_minute: u16,
    pub minutes: u16,
    pub weekdays: u8,
}

/// A departure on a timetable: local minute after midnight and weekdays as
/// bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Departure {
    pub minute: u16,
    pub weekdays: u8,
    /// Cut-off of this departure in minutes before it; none takes the
    /// line's (Entscheidung 45).
    #[serde(default)]
    pub cutoff_minutes: Option<u16>,
}

/// A stop of a tour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TourStop {
    /// A building: address of recipients, business with a ramp.
    Building(BuildingId),
    /// A site: counter, mailbox, locker, other own site.
    Site(SiteId),
}

/// Kind of leg a contract is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegKind {
    PickupTour,
    Line,
    ContainerRun,
    DeliveryTour,
}

/// The leg of a contract: its kind and the sites at both ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ContractLeg {
    pub kind: LegKind,
    pub from: SiteId,
    pub to: SiteId,
}

/// Days and daily time window of a contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TimeWindow {
    pub first_day: u32,
    pub last_day: u32,
    pub start_minute: u16,
    pub end_minute: u16,
    /// Latest local minute the carrier may pick up.
    #[serde(default)]
    pub latest_pickup_minute: Option<u16>,
}

/// How a firm shows itself: colour only, or colour and logo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrandStyle {
    ColorOnly,
    ColorAndLogo,
}

/// Which part of a site's hull takes the firm colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaintScope {
    /// Only the colour band under the roof edge.
    Band,
    Roof,
    WholeBuilding,
}

// ----- values of contract addendum 1 (wishes of the tracks, 10./11.12.2026) -----

/// What a contract moves (Entscheidung 65).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractUnit {
    Parcels,
    RollCage,
    Container,
}

impl ContractUnit {
    pub const ALL: [ContractUnit; 3] = [
        ContractUnit::Parcels,
        ContractUnit::RollCage,
        ContractUnit::Container,
    ];
}

/// Why a contract day counts as broken (`contract.breached`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreachReason {
    NotPickedUp,
    Late,
    Lost,
    Damaged,
}

impl BreachReason {
    pub const ALL: [BreachReason; 4] = [
        BreachReason::NotPickedUp,
        BreachReason::Late,
        BreachReason::Lost,
        BreachReason::Damaged,
    ];
}

/// Why a running contract ended early (`contract.cancelled`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractEndReason {
    PrincipalLiquidated,
    TooManyBreaches,
}

impl ContractEndReason {
    pub const ALL: [ContractEndReason; 2] = [
        ContractEndReason::PrincipalLiquidated,
        ContractEndReason::TooManyBreaches,
    ];
}

/// Why a handover to a partner did not happen (`handover.rejected`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandoverRefusal {
    StoreFull,
    InsufficientFunds,
    NoRoute,
    AlreadyCarried,
}

impl HandoverRefusal {
    pub const ALL: [HandoverRefusal; 4] = [
        HandoverRefusal::StoreFull,
        HandoverRefusal::InsufficientFunds,
        HandoverRefusal::NoRoute,
        HandoverRefusal::AlreadyCarried,
    ];
}

/// Direction of a standing agreement as seen by the asking firm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgreementDirection {
    Outgoing,
    Incoming,
}

impl AgreementDirection {
    pub const ALL: [AgreementDirection; 2] = [
        AgreementDirection::Outgoing,
        AgreementDirection::Incoming,
    ];
}

/// State of a contract or an agreement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DealState {
    Open,
    Running,
    Ending,
    Ended,
}

impl DealState {
    pub const ALL: [DealState; 4] = [
        DealState::Open,
        DealState::Running,
        DealState::Ending,
        DealState::Ended,
    ];
}

/// Why the trust of a firm in a country changed (`trust.changed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrustReason {
    Fulfilled,
    Breached,
}

impl TrustReason {
    pub const ALL: [TrustReason; 2] = [
        TrustReason::Fulfilled,
        TrustReason::Breached,
    ];
}

/// Outcome of a tour stop (`tour.stop_done`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopOutcome {
    Served,
    Closed,
    OutsideWindow,
    ShiftEnd,
}

impl StopOutcome {
    pub const ALL: [StopOutcome; 4] = [
        StopOutcome::Served,
        StopOutcome::Closed,
        StopOutcome::OutsideWindow,
        StopOutcome::ShiftEnd,
    ];

    /// Text key, e.g. `chain-c-tour-outcome-served`.
    pub fn text_key(self) -> String {
        text_key("chain-c-tour-outcome-", self)
    }
}

/// Why a tour ended (`tour.ended`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TourEndReason {
    Done,
    ShiftEnd,
}

impl TourEndReason {
    pub const ALL: [TourEndReason; 2] = [
        TourEndReason::Done,
        TourEndReason::ShiftEnd,
    ];

    /// Text key, e.g. `chain-c-tour-end-done`.
    pub fn text_key(self) -> String {
        text_key("chain-c-tour-end-", self)
    }
}

/// Why a tour did not start (`tour.held`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TourHoldReason {
    NoDriver,
    NoVehicle,
    Unreachable,
}

impl TourHoldReason {
    pub const ALL: [TourHoldReason; 3] = [
        TourHoldReason::NoDriver,
        TourHoldReason::NoVehicle,
        TourHoldReason::Unreachable,
    ];

    /// Text key, e.g. `chain-c-tour-held-no-driver`.
    pub fn text_key(self) -> String {
        text_key("chain-c-tour-held-", self)
    }
}

/// Kind of tour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TourKind {
    Pickup,
    Delivery,
}

impl TourKind {
    pub const ALL: [TourKind; 2] = [
        TourKind::Pickup,
        TourKind::Delivery,
    ];

    /// Text key, e.g. `chain-c-tour-kind-pickup`.
    pub fn text_key(self) -> String {
        text_key("chain-c-tour-kind-", self)
    }
}

/// One step at a tour stop, in the order they happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopStep {
    Park,
    Alight,
    DoorOpen,
    Walk,
    Ring,
    Wait,
    HandOver,
    Drop,
    Mailbox,
    DoorClose,
    Board,
}

impl StopStep {
    pub const ALL: [StopStep; 11] = [
        StopStep::Park,
        StopStep::Alight,
        StopStep::DoorOpen,
        StopStep::Walk,
        StopStep::Ring,
        StopStep::Wait,
        StopStep::HandOver,
        StopStep::Drop,
        StopStep::Mailbox,
        StopStep::DoorClose,
        StopStep::Board,
    ];

    /// Text key, e.g. `chain-c-step-park`.
    pub fn text_key(self) -> String {
        text_key("chain-c-step-", self)
    }
}

/// Why a shipment went back from a tour into the store (`parcel.back_in_store`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackReason {
    ShiftEnd,
    Closed,
    LockerFull,
    NotTaken,
}

impl BackReason {
    pub const ALL: [BackReason; 4] = [
        BackReason::ShiftEnd,
        BackReason::Closed,
        BackReason::LockerFull,
        BackReason::NotTaken,
    ];
}

/// Why a line trip did not run (`line.cancelled`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineCancelReason {
    NoDriver,
    NoVehicle,
    SiteClosed,
}

impl LineCancelReason {
    pub const ALL: [LineCancelReason; 3] = [
        LineCancelReason::NoDriver,
        LineCancelReason::NoVehicle,
        LineCancelReason::SiteClosed,
    ];
}

/// Whether a line runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineState {
    Active,
    Inactive,
}

impl LineState {
    pub const ALL: [LineState; 2] = [
        LineState::Active,
        LineState::Inactive,
    ];
}

/// Who set a chute of a sorting plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetBy {
    Dispatcher,
    Player,
}

impl SetBy {
    pub const ALL: [SetBy; 2] = [
        SetBy::Dispatcher,
        SetBy::Player,
    ];
}

/// Why a container missed its trip (`unit.left_behind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeftBehindReason {
    NoSlot,
    Cutoff,
    CraneStopped,
}

impl LeftBehindReason {
    pub const ALL: [LeftBehindReason; 3] = [
        LeftBehindReason::NoSlot,
        LeftBehindReason::Cutoff,
        LeftBehindReason::CraneStopped,
    ];
}

/// Why a firm let a citizen go (`staff.dismissed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DismissReason {
    Liquidation,
    Released,
}

impl DismissReason {
    pub const ALL: [DismissReason; 2] = [
        DismissReason::Liquidation,
        DismissReason::Released,
    ];
}

/// State of a firm (`firm.profile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirmStatus {
    Active,
    Liquidated,
}

impl FirmStatus {
    pub const ALL: [FirmStatus; 2] = [
        FirmStatus::Active,
        FirmStatus::Liquidated,
    ];
}

/// Who holds a loyalty: a citizen or a business.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoyaltyHolder {
    Citizen(CitizenId),
    Business(BuildingId),
}

/// Where a container is handled: at a firm's site, or at the public
/// terminal of a port, station or airport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dock {
    Site(SiteId),
    Terminal { city: CityId, mode: TransportMode },
}

/// What happened to the shipments of one tour stop (`tour.stop_done`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopCounts {
    pub handed_over: u16,
    pub mailbox: u16,
    pub doorstep: u16,
    pub back_to_counter: u16,
    pub returned_to_store: u16,
    pub collected: u16,
    pub left_behind: u16,
}

// ----- answers of the queries -----
//
// Every answer carries `implemented`: false while the owning track has not
// filled its body yet, so the scenario scripts (track S) can tell which
// stations work.

/// `parcel.trace`: every station of one shipment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParcelTraceView {
    pub implemented: bool,
    pub parcel: Option<Parcel>,
    pub stations: Vec<Station>,
}

/// One line of `parcel.list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParcelRow {
    pub parcel: ParcelId,
    pub tier: ParcelTierId,
    pub state: ParcelStatus,
    pub at: Place,
    pub service: FirmId,
    pub carrier: FirmId,
}

/// `parcel.list`: shipments filtered by place, state and service.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParcelListView {
    pub implemented: bool,
    pub at: Option<Place>,
    pub state: Option<ParcelStatus>,
    pub service: Option<FirmId>,
    pub parcels: Vec<ParcelRow>,
}

/// A post of a site with its staffing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostRow {
    pub post: PostId,
    pub part: Option<PartNo>,
    pub shift: Shift,
    pub citizen: Option<CitizenId>,
}

/// `site.info`: roles, store, posts, throughput and backlog of a site.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteInfoView {
    pub implemented: bool,
    pub site: Option<SiteId>,
    pub firm: Option<FirmId>,
    /// None for a site the firm built itself.
    pub rent: Option<RentKind>,
    pub city: Option<CityId>,
    pub building: Option<BuildingId>,
    pub lot: Option<LotId>,
    pub roles: Vec<SiteRole>,
    pub hours: Vec<Shift>,
    pub open: bool,
    /// Citizens waiting at the counter, first in front.
    pub queue: Vec<CitizenId>,
    /// Shipments waiting for their recipients.
    pub pickups: u32,
    pub lockers: Vec<LockerRow>,
    pub next_collection: Option<Tick>,
    /// When the site closes for good (`site.closing`).
    pub closing: Option<Tick>,
    pub store_used: u32,
    pub store_capacity: u32,
    pub posts: Vec<PostRow>,
    pub gates: Vec<GateRow>,
    pub units_empty: Vec<UnitStock>,
    pub throughput_per_hour: u32,
    pub backlog: u32,
    /// Text key of the main reason of the backlog.
    pub backlog_reason: Option<String>,
    pub brand: Option<BrandStyle>,
    pub paint: Option<PaintScope>,
}

/// Compartments of one size of a site's lockers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockerRow {
    pub tier: ParcelTierId,
    pub used: u16,
    pub total: u16,
}

/// A dock gate of a site with the vehicle at it and those waiting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateRow {
    pub part: PartNo,
    pub vehicle: Option<VehicleId>,
    pub waiting: u16,
}

/// Empty containers of one kind at a site.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitStock {
    pub kind: UnitKindId,
    pub empty: u16,
}

/// `site.sortplan`: chutes and their destinations.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortplanView {
    pub implemented: bool,
    pub site: Option<SiteId>,
    pub chutes: Vec<ChuteRow>,
    /// Compartments of the letter line.
    pub compartments: Vec<CompartmentRow>,
}

/// A chute of a sorting plan and who set it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChuteRow {
    pub chute: ChuteId,
    pub target: ChuteTarget,
    pub set_by: SetBy,
}

/// A compartment of the letter line and its destination.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompartmentRow {
    pub compartment: u16,
    pub target: ChuteTarget,
}

/// A line of a firm's network with its timetable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRow {
    pub line: LineId,
    pub from: SiteId,
    pub to: SiteId,
    pub mode: TransportMode,
    pub departures: Vec<Departure>,
    /// Planned local arrival minute of each departure, in the same order.
    pub arrivals: Vec<u16>,
    pub cutoff_minutes: u16,
    pub vehicle: Option<VehicleId>,
    pub driver: Option<CitizenId>,
    pub state: LineState,
    pub reason: Option<LineCancelReason>,
}

/// `firm.network`: sites, lines and their timetables.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmNetworkView {
    pub implemented: bool,
    pub firm: Option<FirmId>,
    pub brand: Option<BrandStyle>,
    pub color_rgb: Option<u32>,
    pub sites: Vec<NetworkSiteRow>,
    pub lines: Vec<LineRow>,
}

/// A site in `firm.network`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkSiteRow {
    pub site: SiteId,
    pub city: CityId,
    pub post_code: PostCode,
    pub roles: Vec<SiteRole>,
}

/// A trip of a line under way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineTrip {
    pub vehicle: VehicleId,
    pub driver: Option<CitizenId>,
    pub departed: Tick,
    pub arrives: Tick,
    pub progress_permille: u16,
}

/// `line.info`: one line with its current trip.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineInfoView {
    pub implemented: bool,
    pub line: Option<LineRow>,
    pub trip: Option<LineTrip>,
}

/// One row of a site's routing table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteRow {
    pub post_code: PostCode,
    pub next_site: Option<SiteId>,
    pub line: Option<LineId>,
    pub next_departure: Option<Tick>,
    pub next_cutoff: Option<Tick>,
    pub reachable: bool,
}

/// `route.table`: per destination postal code the next site and departure.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteTableView {
    pub implemented: bool,
    pub site: Option<SiteId>,
    pub rows: Vec<RouteRow>,
}

/// `tour.info`: stop list, vehicle, driver and progress of a tour.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TourInfoView {
    pub implemented: bool,
    pub tour: Option<TourId>,
    pub site: Option<SiteId>,
    pub district: Option<u16>,
    pub kind: Option<TourKind>,
    pub vehicle: Option<VehicleId>,
    pub driver: Option<CitizenId>,
    pub stops: Vec<TourStop>,
    pub next_stop: u16,
    /// The step the driver is at now (another firm sees only this, the
    /// vehicle and `next_stop`, C-93).
    pub step: Option<StopStep>,
    pub parcels: u32,
    pub left_behind: Vec<ParcelId>,
    pub rows: Vec<TourStopRow>,
}

/// One stop of a tour with its steps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TourStopRow {
    pub stop: u16,
    pub parcels: Vec<ParcelId>,
    pub begin: Tick,
    pub end: Tick,
    pub steps: Vec<StepRow>,
}

/// One step of a tour stop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRow {
    pub step: StopStep,
    pub begin: Tick,
    pub end: Tick,
}

/// `unit.info`: kind, state, destination, holder and content of a container.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitInfoView {
    pub implemented: bool,
    pub unit: Option<UnitId>,
    pub firm: Option<FirmId>,
    pub kind: Option<UnitKindId>,
    pub state: Option<UnitStatus>,
    pub target: Option<ChuteTarget>,
    pub at: Option<Place>,
    pub cells_used: u32,
    pub cells_total: u32,
    pub letters: u32,
    pub parcels: Vec<ParcelId>,
    /// Containers inside this one.
    pub units: Vec<UnitId>,
    /// Letters in delivery order.
    pub sequenced: bool,
}

/// One trip of a public ship, train or plane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoyageRow {
    pub voyage: VoyageId,
    pub mode: TransportMode,
    pub from_city: CityId,
    pub to_city: CityId,
    pub departs: Tick,
    pub arrives: Tick,
    pub cutoff: Tick,
    pub slots_total: u16,
    pub free_slots: u16,
    pub price: Cents,
    pub progress_permille: u16,
    pub delay_ticks: u32,
}

/// `voyage.list`: public trips with free places.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoyageListView {
    pub implemented: bool,
    pub voyages: Vec<VoyageRow>,
}

/// `citizen.parcels`: what a citizen sent and receives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitizenParcelsView {
    pub implemented: bool,
    pub citizen: Option<CitizenId>,
    pub sent: Vec<ParcelId>,
    pub received: Vec<ParcelId>,
}

/// One row of `chain.stats`: per firm and country.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainStatsRow {
    pub firm: FirmId,
    pub country: CountryId,
    pub delivered: u32,
    /// Average time from acceptance to delivery in ticks.
    pub transit_ticks_avg: u64,
    pub backlog: u32,
    pub lost: u32,
    /// Shipments created, without a route and not paid for, per occasion
    /// (A-37).
    pub occasions: Vec<OccasionCounts>,
}

/// Counters of one occasion (`Occasion::KINDS`) in `chain.stats`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OccasionCounts {
    pub occasion: String,
    pub created: u32,
    pub no_route: u32,
    pub no_money: u32,
}

/// `citizen.contacts`: the people a citizen writes to and sends gifts to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitizenContactsView {
    pub implemented: bool,
    pub citizen: Option<CitizenId>,
    pub contacts: Vec<CitizenId>,
}

/// `chain.stats`: transit times, backlogs and losses per firm and country.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainStatsView {
    pub implemented: bool,
    pub rows: Vec<ChainStatsRow>,
}

/// One contract in `contract.list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractRow {
    pub contract: ContractId,
    pub client: FirmId,
    pub carrier: Option<FirmId>,
    pub leg: ContractLeg,
    pub window: TimeWindow,
    pub unit: ContractUnit,
    pub parcels: u32,
    pub state: DealState,
    /// Amounts only for the two firms of the contract (Entscheidung 74).
    pub payment: Option<Cents>,
    pub penalty_late: Option<Cents>,
    pub penalty_lost: Option<Cents>,
    pub penalty_damaged: Option<Cents>,
}

/// `contract.info`: one contract with its days.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractInfoView {
    pub implemented: bool,
    pub contract: Option<ContractRow>,
    pub fulfilled_days: u32,
    pub breached_days: u32,
}

/// Trust of a firm in one country.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustRow {
    pub country: CountryId,
    pub trust: i32,
    pub level: u8,
    /// Open contracts the firm may hold there.
    pub open_limit: u16,
}

/// `firm.trust`: trust of a firm per country.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmTrustView {
    pub implemented: bool,
    pub firm: Option<FirmId>,
    pub rows: Vec<TrustRow>,
}

/// `contract.list`: open and running contracts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractListView {
    pub implemented: bool,
    pub contracts: Vec<ContractRow>,
}

/// One finding of the building check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingRow {
    pub finding: BuildFinding,
    pub text_key: String,
    pub floor: Option<FloorNo>,
    pub at: Option<GridPoint>,
    pub room: Option<RoomId>,
    pub wall: Option<WallId>,
    pub part: Option<PartNo>,
}

/// `site.check`: findings of the building check of a site.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteCheckView {
    pub implemented: bool,
    pub site: Option<SiteId>,
    pub findings: Vec<FindingRow>,
}

/// `build.preview`: length, area and cost of a wall before it is built.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildPreviewView {
    pub implemented: bool,
    pub length_m: u32,
    /// Area of the room the wall would close, if any.
    pub room_area_m2: u32,
    pub cost: Cents,
    pub findings: Vec<BuildFinding>,
}

/// One agreement in `firm.agreements`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgreementRow {
    pub agreement: AgreementId,
    pub partner: FirmId,
    pub direction: AgreementDirection,
    pub state: DealState,
    pub ends_day: Option<u32>,
    /// Amounts only for the two firms of the agreement (Entscheidung 74).
    pub rate: Option<Cents>,
    pub penalty_lost: Option<Cents>,
    pub penalty_late: Option<Cents>,
}

/// `firm.agreements`: standing agreements of a firm with other firms.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmAgreementsView {
    pub implemented: bool,
    pub firm: Option<FirmId>,
    pub agreements: Vec<AgreementRow>,
}

/// `build.plan`: the shell and draft of a site or lot with the ids of its
/// walls, rooms, openings, yards and parts (shared by tracks K and L).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildPlanView {
    pub implemented: bool,
    pub on: Option<BuildOn>,
    pub site: Option<SiteId>,
    pub lot: Option<LotId>,
    /// The hull is rented and cannot be changed.
    pub shell_fixed: bool,
    pub shell: Option<buildkit::ShellData>,
    pub walls: Vec<PlanWall>,
    pub rooms: Vec<PlanRoom>,
    pub openings: Vec<PlanOpening>,
    pub yards: Vec<PlanYard>,
    pub parts: Vec<PlanPart>,
    pub roles: Vec<SiteRole>,
    /// Cost of everything still in the draft (`build.confirm`).
    pub draft_cost: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanWall {
    pub wall: WallId,
    pub floor: FloorNo,
    pub from: GridPoint,
    pub to: GridPoint,
    pub draft: bool,
}

/// A room with its number inside the shell (`local`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRoom {
    pub room: RoomId,
    pub local: u32,
    pub kind: Option<RoomKindId>,
    pub area_m2: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanOpening {
    pub opening: OpeningId,
    pub wall: WallId,
    pub at_m: u16,
    pub kind: OpeningKindId,
    pub local: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanYard {
    pub yard: YardId,
    pub kind: YardKindId,
    pub rect: crate::command::LotRect,
    /// Joined to a street.
    pub connected: bool,
    pub draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanPart {
    pub part: PartNo,
    pub kind: GridPartId,
    pub at: PartCell,
    pub quarter_turns: u8,
    pub draft: bool,
}

/// A saved template of a firm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateRow {
    pub template: TemplateId,
    pub name: String,
    pub parts: u32,
}

/// `template.list`: the templates of a firm.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateListView {
    pub implemented: bool,
    pub firm: Option<FirmId>,
    pub templates: Vec<TemplateRow>,
}

/// `blueprint.site`: a site written as a blueprint (to copy or save).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlueprintSiteView {
    pub implemented: bool,
    pub site: Option<SiteId>,
    /// The blueprint text (`engine/blueprint`).
    pub blueprint: Option<String>,
}

/// What an auction lot sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuctionAsset {
    Site(SiteId),
    Vehicle(VehicleId),
}

/// One lot of an auction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuctionRow {
    pub lot: AuctionLotId,
    pub asset: AuctionAsset,
    pub min_bid: Cents,
    pub best_bid: Option<Cents>,
    pub closes: Tick,
}

/// `auction.list`: lots for sale after a liquidation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuctionListView {
    pub implemented: bool,
    pub lots: Vec<AuctionRow>,
}

/// `firm.profile`: how a firm appears and whether it is still in business.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmProfileView {
    pub implemented: bool,
    pub firm: Option<FirmId>,
    pub brand: Option<BrandStyle>,
    pub color_rgb: Option<u32>,
    pub status: Option<FirmStatus>,
    /// The country whose state post this firm is.
    pub state_post_of: Option<CountryId>,
}

// ----- states and owners -----

/// For every shipment state the events that lead into it.
pub const STATE_EVENTS: &[(ParcelStatus, &[&str])] = &[
    (ParcelStatus::Created, &["parcel.created"]),
    (ParcelStatus::Accepted, &["parcel.accepted"]),
    (
        ParcelStatus::InTransit,
        &[
            "parcel.collected",
            "line.departed",
            "voyage.departed",
            "handover.done",
            "parcel.back_in_store",
        ],
    ),
    (ParcelStatus::AtCustoms, &["customs.arrived"]),
    (ParcelStatus::OutForDelivery, &["tour.started"]),
    (ParcelStatus::Delivered, &["parcel.delivered"]),
    (ParcelStatus::Returned, &["parcel.returned"]),
    (ParcelStatus::Lost, &["parcel.lost", "parcel.stolen"]),
    (ParcelStatus::Seized, &["customs.seized"]),
];

/// Kind of a name in the owner table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NameKind {
    Command,
    Event,
    Query,
}

/// One name of the chain and the track (Spur) and file that fill it.
#[derive(Clone, Copy, Debug)]
pub struct Owner {
    pub name: &'static str,
    pub kind: NameKind,
    /// Track letter of the parallel plan (`'0'` for track 0 itself).
    pub track: char,
    /// File under `crates/sim/src/chain/` that holds the body.
    pub file: &'static str,
    /// Queries only: false if only the firm itself may ask
    /// (`query.<name>` with another `viewer` gives `E-QUERY-0003`).
    pub public: bool,
}

const fn own(
    kind: NameKind,
    name: &'static str,
    track: char,
    file: &'static str,
    public: bool,
) -> Owner {
    Owner {
        name,
        kind,
        track,
        file,
        public,
    }
}

use NameKind::{Command as C, Event as E, Query as Q};

/// Every command, event and query of the chain with its owner. Rejection
/// codes belong to the owner of the command they start with
/// (`build.wall.bad_angle` to `build.wall`); `command.*` codes to track 0.
pub const OWNERS: &[Owner] = &[
    // commands
    own(C, "build.wall", 'K', "build.rs", true),
    own(C, "build.remove_wall", 'K', "build.rs", true),
    own(C, "build.room_kind", 'K', "build.rs", true),
    own(C, "build.opening", 'K', "build.rs", true),
    own(C, "build.floor", 'K', "build.rs", true),
    own(C, "build.yard", 'K', "build.rs", true),
    own(C, "build.floor_height", 'K', "build.rs", true),
    own(C, "site.auto_fit", 'K', "build.rs", true),
    own(C, "site.rent", 'B', "site.rs", true),
    own(C, "site.close", 'B', "site.rs", true),
    own(C, "route.set", 'C', "tour.rs", true),
    own(C, "line.set", 'G', "line.rs", true),
    own(C, "sortplan.set", 'E', "sorting.rs", true),
    own(C, "slot.book", 'H', "voyage.rs", true),
    own(C, "contract.offer", 'I', "contract.rs", true),
    own(C, "contract.accept", 'I', "contract.rs", true),
    own(C, "handover.agree", 'I', "handover.rs", true),
    own(C, "staff.hire", 'B', "staff.rs", true),
    own(C, "grid.place", 'K', "build.rs", true),
    own(C, "grid.remove", 'K', "build.rs", true),
    own(C, "grid.rotate", 'K', "build.rs", true),
    own(C, "grid.move", 'K', "build.rs", true),
    own(C, "grid.draw_line", 'K', "build.rs", true),
    own(C, "grid.apply_blueprint", 'K', "build.rs", true),
    own(C, "firm.set_brand", 'B', "site.rs", true),
    own(C, "site.set_paint", 'K', "build.rs", true),
    own(C, "site.save_template", 'K', "build.rs", true),
    own(C, "build.confirm", 'K', "build.rs", true),
    own(C, "build.cancel", 'K', "build.rs", true),
    own(C, "site.set_hours", 'B', "site.rs", true),
    own(C, "contract.withdraw", 'I', "contract.rs", true),
    own(C, "handover.cancel", 'I', "handover.rs", true),
    own(C, "handover.allow_postage", 'I', "handover.rs", true),
    own(C, "line.remove", 'G', "line.rs", true),
    own(C, "build.remove_opening", 'K', "build.rs", true),
    own(C, "build.remove_yard", 'K', "build.rs", true),
    own(C, "build.remove_floor", 'K', "build.rs", true),
    own(C, "template.delete", 'K', "build.rs", true),
    own(C, "template.apply", 'K', "build.rs", true),
    own(C, "auction.bid", 'O', "state_post.rs", true),
    // events: stations of the chain
    own(E, "parcel.created", 'A', "parcel.rs", true),
    own(E, "parcel.accepted", 'B', "counter.rs", true),
    own(E, "parcel.accept.rejected", 'B', "counter.rs", true),
    own(E, "parcel.collected", 'C', "tour.rs", true),
    own(E, "parcel.scanned", 'E', "sorting.rs", true),
    own(E, "parcel.missorted", 'E', "sorting.rs", true),
    own(E, "parcel.sorted", 'E', "sorting.rs", true),
    own(E, "parcel.delivered", 'C', "delivery.rs", true),
    own(E, "parcel.dropped", 'C', "delivery.rs", true),
    own(E, "parcel.stolen", 'C', "delivery.rs", true),
    own(E, "parcel.damaged", 'C', "delivery.rs", true),
    own(E, "parcel.returned", 'C', "delivery.rs", true),
    own(E, "parcel.lost", 'A', "parcel.rs", true),
    own(E, "unit.closed", 'E', "units.rs", true),
    own(E, "unit.loaded", 'E', "units.rs", true),
    own(E, "unit.unloaded", 'E', "units.rs", true),
    own(E, "tour.started", 'C', "tour.rs", true),
    own(E, "tour.stop_done", 'C', "tour.rs", true),
    own(E, "tour.ended", 'C', "tour.rs", true),
    own(E, "line.departed", 'G', "line.rs", true),
    own(E, "line.arrived", 'G', "line.rs", true),
    own(E, "voyage.departed", 'H', "voyage.rs", true),
    own(E, "voyage.arrived", 'H', "voyage.rs", true),
    own(E, "customs.arrived", 'H', "border.rs", true),
    own(E, "customs.cleared", 'H', "border.rs", true),
    own(E, "customs.seized", 'H', "border.rs", true),
    own(E, "handover.done", 'I', "handover.rs", true),
    own(E, "loyalty.changed", 'C', "delivery.rs", true),
    // events: accepted commands
    own(E, "build.wall_built", 'K', "build.rs", true),
    own(E, "build.wall_removed", 'K', "build.rs", true),
    own(E, "build.room_changed", 'K', "build.rs", true),
    own(E, "build.opening_built", 'K', "build.rs", true),
    own(E, "build.floor_added", 'K', "build.rs", true),
    own(E, "build.yard_built", 'K', "build.rs", true),
    own(E, "build.floor_height_changed", 'K', "build.rs", true),
    own(E, "site.fitted", 'K', "build.rs", true),
    own(E, "site.rented", 'B', "site.rs", true),
    own(E, "site.closed", 'B', "site.rs", true),
    own(E, "route.changed", 'C', "tour.rs", true),
    own(E, "line.changed", 'G', "line.rs", true),
    own(E, "sortplan.changed", 'E', "sorting.rs", true),
    own(E, "slot.booked", 'H', "voyage.rs", true),
    own(E, "contract.offered", 'I', "contract.rs", true),
    own(E, "contract.accepted", 'I', "contract.rs", true),
    own(E, "handover.agreed", 'I', "handover.rs", true),
    own(E, "staff.hired", 'B', "staff.rs", true),
    own(E, "grid.part_placed", 'K', "build.rs", true),
    own(E, "grid.part_removed", 'K', "build.rs", true),
    own(E, "grid.part_rotated", 'K', "build.rs", true),
    own(E, "grid.part_moved", 'K', "build.rs", true),
    own(E, "grid.line_drawn", 'K', "build.rs", true),
    own(E, "grid.blueprint_applied", 'K', "build.rs", true),
    own(E, "firm.brand_changed", 'B', "site.rs", true),
    own(E, "site.painted", 'K', "build.rs", true),
    own(E, "site.template_saved", 'K', "build.rs", true),
    own(E, "build.confirmed", 'K', "build.rs", true),
    own(E, "build.cancelled", 'K', "build.rs", true),
    own(E, "site.hours_set", 'B', "site.rs", true),
    own(E, "staff.released", 'B', "staff.rs", true),
    own(E, "site.closing", 'B', "site.rs", true),
    own(E, "site.roles_changed", 'B', "site.rs", true),
    own(E, "counter.queue_left", 'B', "counter.rs", true),
    own(E, "tour.held", 'C', "tour.rs", true),
    own(E, "parcel.ready_for_pickup", 'C', "delivery.rs", true),
    own(E, "parcel.back_in_store", 'C', "tour.rs", true),
    own(E, "unit.opened", 'E', "units.rs", true),
    own(E, "line.cancelled", 'G', "line.rs", true),
    own(E, "line.relief_sent", 'G', "line.rs", true),
    own(E, "line.removed", 'G', "line.rs", true),
    own(E, "unit.shortage", 'G', "line.rs", true),
    own(E, "route.unreachable", 'G', "network.rs", true),
    own(E, "terminal.crane_stopped", 'H', "terminal.rs", true),
    own(E, "terminal.crane_resumed", 'H', "terminal.rs", true),
    own(E, "unit.left_behind", 'H', "voyage.rs", true),
    own(E, "contract.withdrawn", 'I', "contract.rs", true),
    own(E, "contract.expired", 'I', "contract.rs", true),
    own(E, "contract.fulfilled", 'I', "contract.rs", true),
    own(E, "contract.breached", 'I', "contract.rs", true),
    own(E, "contract.cancelled", 'I', "contract.rs", true),
    own(E, "handover.proposed", 'I', "handover.rs", true),
    own(E, "handover.cancelled", 'I', "handover.rs", true),
    own(E, "handover.ended", 'I', "handover.rs", true),
    own(E, "handover.rejected", 'I', "handover.rs", true),
    own(E, "handover.postage_set", 'I', "handover.rs", true),
    own(E, "trust.changed", 'I', "contract.rs", true),
    own(E, "debt.opened", 'I', "contract.rs", true),
    own(E, "debt.settled", 'I', "contract.rs", true),
    own(E, "build.opening_removed", 'K', "build.rs", true),
    own(E, "build.yard_removed", 'K', "build.rs", true),
    own(E, "build.floor_removed", 'K', "build.rs", true),
    own(E, "template.deleted", 'K', "build.rs", true),
    own(E, "template.applied", 'K', "build.rs", true),
    own(E, "state_aid.granted", 'O', "state_post.rs", true),
    own(E, "firm.liquidated", 'O', "state_post.rs", true),
    own(E, "market.opened", 'O', "state_post.rs", true),
    own(E, "auction.opened", 'O', "state_post.rs", true),
    own(E, "auction.bid_placed", 'O', "state_post.rs", true),
    own(E, "auction.sold", 'O', "state_post.rs", true),
    own(E, "auction.unsold", 'O', "state_post.rs", true),
    own(E, "staff.dismissed", 'O', "state_post.rs", true),
    // queries
    own(Q, "parcel.trace", 'A', "parcel.rs", true),
    own(Q, "parcel.list", 'A', "parcel.rs", true),
    own(Q, "citizen.parcels", 'A', "parcel.rs", true),
    own(Q, "chain.stats", 'A', "parcel.rs", true),
    own(Q, "site.info", 'B', "site.rs", false),
    own(Q, "site.sortplan", 'E', "sorting.rs", false),
    own(Q, "firm.network", 'G', "network.rs", false),
    own(Q, "route.table", 'G', "network.rs", false),
    own(Q, "tour.info", 'C', "tour.rs", false),
    own(Q, "unit.info", 'E', "units.rs", false),
    own(Q, "voyage.list", 'H', "voyage.rs", true),
    own(Q, "contract.list", 'I', "contract.rs", true),
    own(Q, "firm.agreements", 'I', "handover.rs", true),
    own(Q, "site.check", 'K', "build.rs", false),
    own(Q, "build.preview", 'K', "build.rs", false),
    own(Q, "line.info", 'G', "network.rs", false),
    own(Q, "citizen.contacts", 'A', "parcel.rs", true),
    own(Q, "contract.info", 'I', "contract.rs", true),
    own(Q, "firm.trust", 'I', "contract.rs", true),
    own(Q, "build.plan", 'K', "build.rs", false),
    own(Q, "template.list", 'K', "build.rs", false),
    own(Q, "blueprint.site", 'K', "build.rs", false),
    own(Q, "auction.list", 'O', "state_post.rs", true),
    own(Q, "firm.profile", 'O', "state_post.rs", true),
];

/// Actions the spec gives the player without a name yet. The owning track
/// asks the thread of track 0 for the name when it needs it.
pub const OPEN_NAMES: &[(&str, char)] = &[
    ("staff: dismiss, change shift", 'B'),
    ("delivery districts by hand", 'C'),
];

/// Owner of a command, event or query name of the chain.
pub fn owner(name: &str) -> Option<&'static Owner> {
    OWNERS.iter().find(|o| o.name == name)
}

/// True if `name` (without `query.`) is a query of the chain.
pub fn is_chain_query(name: &str) -> bool {
    OWNERS
        .iter()
        .any(|o| o.kind == NameKind::Query && o.name == name)
}

fn snake<T: Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Every text key the chain's value lists name (refusals, findings,
/// loyalty reasons, tour outcomes and steps); `content-check` requires them
/// in every language.
pub fn text_keys() -> Vec<String> {
    let mut keys: Vec<String> = AcceptRefusal::ALL.iter().map(|r| r.text_key()).collect();
    keys.extend(BuildFinding::ALL.iter().map(|f| f.text_key()));
    keys.extend(LoyaltyReason::ALL.iter().map(|r| r.text_key()));
    keys.extend(StopOutcome::ALL.iter().map(|v| v.text_key()));
    keys.extend(TourEndReason::ALL.iter().map(|v| v.text_key()));
    keys.extend(TourHoldReason::ALL.iter().map(|v| v.text_key()));
    keys.extend(TourKind::ALL.iter().map(|v| v.text_key()));
    keys.extend(StopStep::ALL.iter().map(|v| v.text_key()));
    keys
}

fn text_key<T: Serialize>(prefix: &str, v: T) -> String {
    format!("{prefix}{}", snake(v).replace('_', "-"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventId;
    use std::collections::BTreeSet;

    fn names<T: Serialize>(all: &[T]) -> Vec<String> {
        all.iter().map(snake).collect()
    }

    pub(crate) fn example_parcel() -> Parcel {
        let pc = PostCode {
            country: CountryId(0),
            district: 3,
            quarter: 12,
        };
        Parcel {
            id: ParcelId(77),
            tier: ParcelTierId("s".into()),
            add_ons: vec![AddOnId("fragile".into())],
            sender: Party {
                kind: PartyKind::Citizen(CitizenId(5)),
                address: BuildingId(10),
                post_code: pc,
            },
            recipient: Party {
                kind: PartyKind::Business,
                address: BuildingId(42),
                post_code: pc,
            },
            cause: Occasion::Gift,
            label: Label::Handwritten,
            service: FirmId(0),
            carrier: FirmId(0),
            at: Place::Store(SiteId(1)),
            route: Route {
                next_site: Some(SiteId(2)),
                next_cutoff: Some(Tick(900)),
            },
            condition: Condition::Intact,
            trace: vec![Station {
                tick: Tick(800),
                at: Place::Citizen(CitizenId(5)),
                carrier: FirmId(0),
                cause: Cause::Event { id: EventId(3) },
            }],
            state: ParcelStatus::Accepted,
        }
    }

    /// 0-03: the postal code survives JSON and binary.
    #[test]
    fn post_code_roundtrips() {
        let pc = PostCode {
            country: CountryId(1),
            district: 7,
            quarter: 2,
        };
        let json = serde_json::to_string(&pc).unwrap();
        assert_eq!(serde_json::from_str::<PostCode>(&json).unwrap(), pc);
        let bin = crate::to_binary(&pc).unwrap();
        assert_eq!(crate::from_binary::<PostCode>(&bin).unwrap(), pc);
        assert!(pc < PostCode { district: 8, ..pc });
    }

    /// 0-04, 0-10, 0-11: the shipment has exactly the fields of the spec
    /// plus its state.
    #[test]
    fn parcel_has_the_fields_of_the_spec() {
        let v = serde_json::to_value(example_parcel()).unwrap();
        let keys: BTreeSet<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        let want: BTreeSet<&str> = [
            "id",
            "tier",
            "add_ons",
            "sender",
            "recipient",
            "cause",
            "label",
            "service",
            "carrier",
            "at",
            "route",
            "condition",
            "trace",
            "state",
        ]
        .into();
        assert_eq!(keys, want);
        let station = v["trace"][0].as_object().unwrap();
        let skeys: BTreeSet<&str> = station.keys().map(String::as_str).collect();
        assert_eq!(skeys, ["at", "carrier", "cause", "tick"].into());
        assert!(v["route"].get("next_site").is_some() && v["route"].get("next_cutoff").is_some());
        assert_eq!(v["sender"]["post_code"]["district"], 3);
    }

    /// 0-05, 0-08, 0-09, 0-12, 0-13: the value lists are those of the spec.
    #[test]
    fn value_lists_are_those_of_the_spec() {
        assert_eq!(
            names(&ParcelStatus::ALL),
            [
                "created",
                "accepted",
                "in_transit",
                "at_customs",
                "out_for_delivery",
                "delivered",
                "returned",
                "lost",
                "seized"
            ]
        );
        assert_eq!(names(&Label::ALL), ["printed", "handwritten", "damaged"]);
        assert_eq!(names(&Condition::ALL), ["intact", "damaged", "spoiled"]);
        assert_eq!(
            names(&SiteRole::ALL),
            [
                "acceptance",
                "sorting",
                "delivery",
                "transshipment",
                "fleet",
                "letters"
            ]
        );
        assert_eq!(
            names(&UnitStatus::ALL),
            ["open", "closed", "loaded", "empty"]
        );
        assert_eq!(names(&TransportMode::ALL), ["road", "rail", "sea", "air"]);
        assert_eq!(DeliveryKind::ALL.len(), 6);
        let refusals = names(&AcceptRefusal::ALL);
        assert!(refusals.contains(&"store_full".to_string()));
        assert!(refusals.contains(&"no_route".to_string()));
        // enums with data: check the tag of one value per kind
        let occ = [
            Occasion::Order {
                merchant: BuildingId(1),
            },
            Occasion::Return {
                original: ParcelId(1),
            },
            Occasion::Gift,
            Occasion::PrivateMail,
            Occasion::Invoice,
            Occasion::Notice,
            Occasion::Restock {
                merchant: BuildingId(1),
            },
        ];
        assert_eq!(tags(&occ), Occasion::KINDS);
        let places = [
            Place::Citizen(CitizenId(1)),
            Place::Store(SiteId(1)),
            Place::Part {
                site: SiteId(1),
                part: PartNo(2),
                offset_dm: 0,
            },
            Place::Unit(UnitId(1)),
            Place::Vehicle(VehicleId(1)),
            Place::Doorstep(BuildingId(1)),
            Place::HouseMailbox(BuildingId(1)),
            Place::Thief,
        ];
        assert_eq!(tags(&places), Place::KINDS);
        let targets = [
            ChuteTarget::District(1),
            ChuteTarget::Site(SiteId(1)),
            ChuteTarget::Country(CountryId(1)),
            ChuteTarget::Rest,
        ];
        assert_eq!(tags(&targets), ChuteTarget::KINDS);
    }

    fn tags<T: Serialize>(all: &[T]) -> Vec<String> {
        all.iter()
            .map(|v| match serde_json::to_value(v).unwrap() {
                serde_json::Value::String(s) => s,
                serde_json::Value::Object(m) => m.keys().next().unwrap().clone(),
                other => panic!("unexpected {other}"),
            })
            .collect()
    }

    /// 0-14: four findings with code and text key.
    #[test]
    fn findings_have_codes_and_keys() {
        let codes: Vec<String> = BuildFinding::ALL.iter().map(|f| f.code()).collect();
        assert_eq!(
            codes,
            [
                "room_no_door",
                "post_no_path",
                "dock_no_access",
                "part_wrong_room"
            ]
        );
        assert_eq!(
            BuildFinding::RoomNoDoor.text_key(),
            "chain-k-finding-room-no-door"
        );
        assert_eq!(
            AcceptRefusal::StoreFull.text_key(),
            "chain-b-refusal-store-full"
        );
    }

    /// 0-16, 0-32: every answer type survives JSON and binary and has the
    /// fields of the spec.
    #[test]
    fn answers_roundtrip() {
        fn rt<T: Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(v: T) {
            let json = serde_json::to_string(&v).unwrap();
            assert_eq!(serde_json::from_str::<T>(&json).unwrap(), v);
            let bin = crate::to_binary(&v).unwrap();
            assert_eq!(crate::from_binary::<T>(&bin).unwrap(), v);
        }
        rt(example_parcel());
        rt(ParcelTraceView::default());
        rt(ParcelListView::default());
        rt(SiteInfoView::default());
        rt(SortplanView::default());
        rt(FirmNetworkView::default());
        rt(RouteTableView::default());
        rt(TourInfoView::default());
        rt(UnitInfoView::default());
        rt(VoyageListView::default());
        rt(CitizenParcelsView::default());
        rt(ChainStatsView::default());
        rt(ContractListView::default());
        rt(SiteCheckView::default());
        rt(BuildPreviewView::default());
        rt(FirmAgreementsView::default());
        let has = |v: serde_json::Value, keys: &[&str]| {
            for k in keys {
                assert!(v.get(k).is_some(), "{k} missing in {v}");
            }
        };
        has(
            serde_json::to_value(SiteInfoView::default()).unwrap(),
            &[
                "implemented",
                "roles",
                "store_used",
                "store_capacity",
                "posts",
                "throughput_per_hour",
                "backlog",
            ],
        );
        has(
            serde_json::to_value(ParcelListView::default()).unwrap(),
            &["at", "state", "service", "parcels"],
        );
        has(
            serde_json::to_value(FirmNetworkView::default()).unwrap(),
            &["sites", "lines"],
        );
        has(
            serde_json::to_value(RouteTableView::default()).unwrap(),
            &["rows"],
        );
        has(
            serde_json::to_value(ChainStatsView::default()).unwrap(),
            &["rows"],
        );
        has(
            serde_json::to_value(ParcelTraceView::default()).unwrap(),
            &["stations"],
        );
    }

    /// 0-25: every state has an event that leads into it.
    #[test]
    fn every_state_has_an_event() {
        let states: Vec<ParcelStatus> = STATE_EVENTS.iter().map(|(s, _)| *s).collect();
        assert_eq!(states, ParcelStatus::ALL);
        for (_, events) in STATE_EVENTS {
            for e in *events {
                assert!(
                    OWNERS
                        .iter()
                        .any(|o| o.kind == NameKind::Event && o.name == *e),
                    "{e} is no chain event"
                );
            }
        }
    }

    /// 0-27: no name twice in the owner table; every file is a track file.
    #[test]
    fn owners_are_unique() {
        let mut seen = BTreeSet::new();
        for o in OWNERS {
            assert!(seen.insert(o.name), "{} twice", o.name);
            assert!(o.file.ends_with(".rs"));
            assert!(o.track.is_ascii_uppercase() || o.track == '0');
        }
    }
}
