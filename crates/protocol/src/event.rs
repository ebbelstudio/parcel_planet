//! Events: every consequence of a command or of the simulation itself.
//!
//! Other systems (UI toasts, sound, animation, statistics, self-checks) react
//! to events only, never to internal state changes.

use crate::chain::{
    AcceptRefusal, AuctionAsset, BackReason, BrandStyle, BreachReason, BuildOn, ChuteTarget,
    Condition, ContractEndReason, Conveyance, DeliveryKind, DismissReason, Dock, HandoverRefusal,
    Label, LeftBehindReason, LineCancelReason, LoyaltyHolder, LoyaltyReason, Occasion, PaintScope,
    Party, Place, RentKind, Shift, SiteRole, StopCounts, StopOutcome, TourEndReason,
    TourHoldReason, TransportMode, TrustReason,
};
use crate::command::ServiceRef;
use crate::ids::*;
use crate::units::{Cents, Tick};
use serde::{Deserialize, Serialize};

/// Running number of an event within one game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventId(pub u64);

/// Why something happened. Every number in the game can show its reason by
/// following the causes back to a command or a simulation rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// Caused directly by a command.
    Command { firm: FirmId, seq: u64 },
    /// Follow-up of an earlier event.
    Event { id: EventId },
    /// A rule of the simulation, named like `upkeep.vehicle_daily`.
    Rule { rule: String },
    /// Part of generating the world at game start.
    WorldGen,
}

/// A holder of money. The total over all accounts only changes through
/// known sources (`Mint`), so money never appears from nothing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Account {
    Firm(FirmId),
    Manufacturer(ManufacturerId),
    Citizen(CitizenId),
    /// Workshops and suppliers outside the simulated economy that receive
    /// running costs (maintenance, fuel) until those are simulated.
    Upkeep,
    /// Source of starting capital. Its balance is negative by exactly the
    /// amount of money created.
    Mint,
    /// Treasury of a country: licence prices and fees.
    Country(CountryId),
    /// A city as landlord of counter pitches and street pitches
    /// (Entscheidungen 12 and 15).
    Landlord(CityId),
    /// A shop or business; may go negative until the economy is simulated.
    Business(BuildingId),
}

/// What a money transfer was for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoneyReason {
    StartCapital,
    VehiclePurchase,
    VehicleMaintenance,
    LicensePurchase,
    LicenseFee,
    LandPurchase,
    LandTax,
    // shipment chain (table "Geld" of docs/specs/sendungskette.md)
    Postage,
    Commission,
    Rent,
    Wage,
    SlotFee,
    Handling,
    CustomsFee,
    ContractPayment,
    HandoverFee,
    Penalty,
    Refund,
    Construction,
    CarrierPenalty,
    StateAid,
    AuctionProceeds,
}

/// Why a postal licence was warned or revoked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseIssue {
    /// The licence fee was not paid when due.
    UnpaidFee,
    /// Too few citizens served for the firm's market share.
    Coverage,
    /// Too many lost, damaged or late shipments.
    Quality,
    /// Too many warnings within the warning period.
    Warnings,
}

/// How a citizen travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelMode {
    Walk,
    Bus,
    Car,
}

impl TravelMode {
    pub const ALL: [TravelMode; 3] = [TravelMode::Walk, TravelMode::Bus, TravelMode::Car];

    pub fn index(self) -> usize {
        match self {
            TravelMode::Walk => 0,
            TravelMode::Bus => 1,
            TravelMode::Car => 2,
        }
    }

    pub fn from_index(i: u8) -> TravelMode {
        match i {
            0 => TravelMode::Walk,
            1 => TravelMode::Bus,
            _ => TravelMode::Car,
        }
    }
}

/// Purpose of a citizen trip or stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CitizenActivity {
    Home,
    Work,
    Shopping,
}

/// A game event. Names are in the past tense.
///
/// JSON form: `{"vehicle.purchased": {"firm": 1, ...}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    #[serde(rename = "game.started")]
    GameStarted {
        seed: u64,
        cities: u16,
        citizens: u32,
        firms: u32,
    },
    #[serde(rename = "day.started")]
    DayStarted { day: u32, weekday: u8 },
    /// Weather at a country's capital changed (wind force, direction it
    /// comes from in degrees, precipitation 0 to 3).
    #[serde(rename = "weather.changed")]
    WeatherChanged {
        country: CountryId,
        wind_bft: u8,
        wind_dir_deg: u16,
        precipitation: u8,
    },
    #[serde(rename = "firm.founded")]
    FirmFounded {
        firm: FirmId,
        home_city: CityId,
        name: String,
    },
    #[serde(rename = "money.transferred")]
    MoneyTransferred {
        from: Account,
        to: Account,
        amount: Cents,
        reason: MoneyReason,
    },
    #[serde(rename = "vehicle.purchased")]
    VehiclePurchased {
        firm: FirmId,
        vehicle: VehicleId,
        model: VehicleModelId,
        price: Cents,
    },
    #[serde(rename = "price.tier_changed")]
    PriceTierChanged {
        firm: FirmId,
        service: ServiceRef,
        tier: PriceTierId,
    },
    #[serde(rename = "license.bought")]
    LicenseBought {
        firm: FirmId,
        country: CountryId,
        price: Cents,
    },
    /// A firm bought land; the price went to the treasury of `country`.
    #[serde(rename = "lot.bought")]
    LotBought {
        firm: FirmId,
        lot: LotId,
        city: CityId,
        country: CountryId,
        area_m2: u32,
        price: Cents,
    },
    /// A licence breach: `warnings` now count within the warning period.
    #[serde(rename = "license.warned")]
    LicenseWarned {
        firm: FirmId,
        country: CountryId,
        issue: LicenseIssue,
        warnings: u32,
    },
    /// The licence is gone; it can be bought again from `locked_until_day`.
    #[serde(rename = "license.revoked")]
    LicenseRevoked {
        firm: FirmId,
        country: CountryId,
        issue: LicenseIssue,
        locked_until_day: u32,
    },
    /// Internal citizen event. Only emitted for subscribed citizens.
    #[serde(rename = "citizen.departed")]
    CitizenDeparted {
        citizen: CitizenId,
        from: BuildingId,
        to: BuildingId,
        purpose: CitizenActivity,
        mode: TravelMode,
        arrival: Tick,
    },
    /// Internal citizen event. Only emitted for subscribed citizens.
    #[serde(rename = "citizen.arrived")]
    CitizenArrived {
        citizen: CitizenId,
        at: BuildingId,
        purpose: CitizenActivity,
    },

    // ----- shipment chain (docs/specs/sendungskette.md) -----
    // Every parcel event names the shipment, its place and its carrier.
    #[serde(rename = "parcel.created")]
    ParcelCreated {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        tier: ParcelTierId,
        add_ons: Vec<AddOnId>,
        sender: Party,
        recipient: Party,
        cause: Occasion,
        label: Label,
        service: FirmId,
    },
    #[serde(rename = "parcel.accepted")]
    ParcelAccepted {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        site: SiteId,
    },
    #[serde(rename = "parcel.accept.rejected")]
    ParcelAcceptRejected {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        reason: AcceptRefusal,
        site: SiteId,
        service: FirmId,
    },
    #[serde(rename = "parcel.collected")]
    ParcelCollected {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        tour: TourId,
    },
    /// A scanner read (or failed to read) the label.
    #[serde(rename = "parcel.scanned")]
    ParcelScanned {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        read: bool,
    },
    #[serde(rename = "parcel.missorted")]
    ParcelMissorted {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        target: ChuteTarget,
    },
    #[serde(rename = "parcel.sorted")]
    ParcelSorted {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        target: ChuteTarget,
    },
    #[serde(rename = "parcel.delivered")]
    ParcelDelivered {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        kind: DeliveryKind,
    },
    /// Nobody at home: put on the doorstep.
    #[serde(rename = "parcel.dropped")]
    ParcelDropped {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
    },
    #[serde(rename = "parcel.stolen")]
    ParcelStolen {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        thief: CitizenId,
        service: FirmId,
    },
    #[serde(rename = "parcel.damaged")]
    ParcelDamaged {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        condition: Condition,
    },
    #[serde(rename = "parcel.returned")]
    ParcelReturned {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
    },
    #[serde(rename = "parcel.lost")]
    ParcelLost {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
    },
    #[serde(rename = "unit.closed")]
    UnitClosed {
        unit: UnitId,
        site: SiteId,
        target: ChuteTarget,
        parcels: u32,
    },
    #[serde(rename = "unit.loaded")]
    UnitLoaded {
        unit: UnitId,
        at: Dock,
        into: Conveyance,
    },
    #[serde(rename = "unit.unloaded")]
    UnitUnloaded {
        unit: UnitId,
        at: Dock,
        from: Conveyance,
    },
    #[serde(rename = "tour.started")]
    TourStarted {
        tour: TourId,
        vehicle: VehicleId,
        driver: CitizenId,
    },
    #[serde(rename = "tour.stop_done")]
    TourStopDone {
        tour: TourId,
        stop: u16,
        parcels: u32,
        outcome: StopOutcome,
        counts: StopCounts,
    },
    /// `left_over`: shipments that did not fit or were not reached.
    #[serde(rename = "tour.ended")]
    TourEnded {
        tour: TourId,
        left_over: u32,
        reason: TourEndReason,
        missed_stops: u16,
    },
    #[serde(rename = "line.departed")]
    LineDeparted {
        line: LineId,
        vehicle: VehicleId,
        driver: CitizenId,
        units: u32,
        late_ticks: u32,
        left_behind: Vec<UnitId>,
    },
    #[serde(rename = "line.arrived")]
    LineArrived {
        line: LineId,
        vehicle: VehicleId,
        site: SiteId,
        units: u32,
        late_ticks: u32,
    },
    #[serde(rename = "voyage.departed")]
    VoyageDeparted {
        voyage: VoyageId,
        mode: TransportMode,
        units: u32,
    },
    #[serde(rename = "voyage.arrived")]
    VoyageArrived {
        voyage: VoyageId,
        mode: TransportMode,
        delay_ticks: u32,
    },
    /// A container (or loose shipments) reached the customs of `country`.
    #[serde(rename = "customs.arrived")]
    CustomsArrived {
        unit: UnitId,
        country: CountryId,
        parcels: u32,
    },
    /// `wait_ticks` in the customs queue; the fee goes by money.transferred.
    #[serde(rename = "customs.cleared")]
    CustomsCleared {
        unit: UnitId,
        country: CountryId,
        fee: Cents,
        wait_ticks: u32,
    },
    #[serde(rename = "customs.seized")]
    CustomsSeized {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        country: CountryId,
    },
    #[serde(rename = "handover.done")]
    HandoverDone {
        parcel: ParcelId,
        at: Place,
        from: FirmId,
        to: FirmId,
    },
    #[serde(rename = "loyalty.changed")]
    LoyaltyChanged {
        holder: LoyaltyHolder,
        firm: FirmId,
        change: i32,
        old: i32,
        new: i32,
        reason: LoyaltyReason,
    },
    // accepted commands of the chain
    #[serde(rename = "build.wall_built")]
    BuildWallBuilt {
        site: SiteId,
        wall: WallId,
        floor: FloorNo,
        length_m: u32,
    },
    #[serde(rename = "build.wall_removed")]
    BuildWallRemoved { site: SiteId, wall: WallId },
    #[serde(rename = "build.room_changed")]
    BuildRoomChanged {
        site: SiteId,
        room: RoomId,
        kind: Option<RoomKindId>,
        area_m2: u32,
    },
    #[serde(rename = "build.opening_built")]
    BuildOpeningBuilt {
        site: SiteId,
        wall: WallId,
        opening: OpeningId,
        kind: OpeningKindId,
    },
    #[serde(rename = "build.floor_added")]
    BuildFloorAdded { site: SiteId, floor: FloorNo },
    #[serde(rename = "build.yard_built")]
    BuildYardBuilt {
        site: SiteId,
        yard: YardId,
        kind: YardKindId,
    },
    #[serde(rename = "build.floor_height_changed")]
    BuildFloorHeightChanged {
        site: SiteId,
        floor: FloorNo,
        height_m: u8,
    },
    #[serde(rename = "site.fitted")]
    SiteFitted { site: SiteId, parts: u32 },
    #[serde(rename = "site.rented")]
    SiteRented {
        firm: FirmId,
        site: SiteId,
        building: BuildingId,
        kind: RentKind,
    },
    #[serde(rename = "site.closed")]
    SiteClosed { firm: FirmId, site: SiteId },
    #[serde(rename = "route.changed")]
    RouteChanged { tour: TourId, stops: u16 },
    #[serde(rename = "line.changed")]
    LineChanged {
        line: LineId,
        from: SiteId,
        to: SiteId,
    },
    #[serde(rename = "sortplan.changed")]
    SortplanChanged { site: SiteId, chutes: u16 },
    #[serde(rename = "slot.booked")]
    SlotBooked {
        firm: FirmId,
        slot: SlotId,
        voyage: VoyageId,
        slots: u16,
    },
    #[serde(rename = "contract.offered")]
    ContractOffered {
        contract: ContractId,
        client: FirmId,
    },
    #[serde(rename = "contract.accepted")]
    ContractAccepted {
        contract: ContractId,
        carrier: FirmId,
    },
    #[serde(rename = "handover.agreed")]
    HandoverAgreed {
        agreement: AgreementId,
        firm: FirmId,
        partner: FirmId,
        rate: Cents,
    },
    #[serde(rename = "staff.hired")]
    StaffHired {
        site: SiteId,
        post: PostId,
        citizen: CitizenId,
    },
    #[serde(rename = "grid.part_placed")]
    GridPartPlaced {
        site: SiteId,
        part: PartNo,
        kind: GridPartId,
    },
    #[serde(rename = "grid.part_removed")]
    GridPartRemoved { site: SiteId, part: PartNo },
    #[serde(rename = "grid.part_rotated")]
    GridPartRotated { site: SiteId, part: PartNo },
    #[serde(rename = "grid.part_moved")]
    GridPartMoved { site: SiteId, part: PartNo },
    #[serde(rename = "grid.line_drawn")]
    GridLineDrawn { site: SiteId, parts: u32 },
    #[serde(rename = "grid.blueprint_applied")]
    GridBlueprintApplied {
        site: SiteId,
        blueprint: BlueprintId,
        parts: u32,
    },
    #[serde(rename = "firm.brand_changed")]
    FirmBrandChanged {
        firm: FirmId,
        style: BrandStyle,
        color_rgb: u32,
    },
    #[serde(rename = "site.painted")]
    SitePainted { site: SiteId, scope: PaintScope },
    #[serde(rename = "site.template_saved")]
    SiteTemplateSaved { site: SiteId, template: TemplateId },
    /// The draft of a build session was paid and built.
    #[serde(rename = "build.confirmed")]
    BuildConfirmed {
        firm: FirmId,
        on: BuildOn,
        cost: Cents,
    },
    /// The draft of a build session was thrown away.
    #[serde(rename = "build.cancelled")]
    BuildCancelled { firm: FirmId, on: BuildOn },
    #[serde(rename = "site.hours_set")]
    SiteHoursSet { site: SiteId, hours: Vec<Shift> },
    // contract addendum 1
    #[serde(rename = "staff.released")]
    StaffReleased { site: SiteId, citizen: CitizenId },
    /// A site will close for good at `closes`.
    #[serde(rename = "site.closing")]
    SiteClosing { site: SiteId, closes: Tick },
    #[serde(rename = "site.roles_changed")]
    SiteRolesChanged {
        site: SiteId,
        old: Vec<SiteRole>,
        new: Vec<SiteRole>,
    },
    /// A customer waited too long and left the queue.
    #[serde(rename = "counter.queue_left")]
    CounterQueueLeft { site: SiteId, citizen: CitizenId },
    /// A tour could not start.
    #[serde(rename = "tour.held")]
    TourHeld {
        site: SiteId,
        district: u16,
        reason: TourHoldReason,
    },
    /// The recipient may pick the shipment up until `until`.
    #[serde(rename = "parcel.ready_for_pickup")]
    ParcelReadyForPickup {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        until: Tick,
    },
    /// A shipment came back from a tour into the store.
    #[serde(rename = "parcel.back_in_store")]
    ParcelBackInStore {
        parcel: ParcelId,
        at: Place,
        carrier: FirmId,
        reason: BackReason,
    },
    #[serde(rename = "unit.opened")]
    UnitOpened { unit: UnitId, site: SiteId },
    /// A trip of a line did not run.
    #[serde(rename = "line.cancelled")]
    LineCancelled { line: LineId, reason: LineCancelReason },
    #[serde(rename = "line.relief_sent")]
    LineReliefSent {
        line: LineId,
        vehicle: VehicleId,
        broken_vehicle: VehicleId,
    },
    #[serde(rename = "line.removed")]
    LineRemoved { line: LineId },
    /// Few empty containers of a kind left at a site.
    #[serde(rename = "unit.shortage")]
    UnitShortage {
        site: SiteId,
        kind: UnitKindId,
        empty: u16,
    },
    /// Shipments at a site have no route to their destination.
    #[serde(rename = "route.unreachable")]
    RouteUnreachable { site: SiteId, parcels: u32 },
    #[serde(rename = "terminal.crane_stopped")]
    TerminalCraneStopped {
        city: CityId,
        mode: TransportMode,
        wind_bft: u8,
    },
    #[serde(rename = "terminal.crane_resumed")]
    TerminalCraneResumed {
        city: CityId,
        mode: TransportMode,
        wind_bft: u8,
    },
    #[serde(rename = "unit.left_behind")]
    UnitLeftBehind {
        unit: UnitId,
        voyage: VoyageId,
        reason: LeftBehindReason,
    },
    #[serde(rename = "contract.withdrawn")]
    ContractWithdrawn { contract: ContractId },
    /// Nobody accepted an offer in time.
    #[serde(rename = "contract.expired")]
    ContractExpired { contract: ContractId },
    #[serde(rename = "contract.fulfilled")]
    ContractFulfilled { contract: ContractId, day: u32 },
    #[serde(rename = "contract.breached")]
    ContractBreached {
        contract: ContractId,
        day: u32,
        reason: BreachReason,
    },
    #[serde(rename = "contract.cancelled")]
    ContractCancelled {
        contract: ContractId,
        reason: ContractEndReason,
    },
    #[serde(rename = "handover.proposed")]
    HandoverProposed {
        agreement: AgreementId,
        firm: FirmId,
        partner: FirmId,
    },
    /// Notice given; the agreement ends on `ends_day`.
    #[serde(rename = "handover.cancelled")]
    HandoverCancelled {
        agreement: AgreementId,
        ends_day: u32,
    },
    #[serde(rename = "handover.ended")]
    HandoverEnded { agreement: AgreementId },
    #[serde(rename = "handover.rejected")]
    HandoverRejected {
        parcel: ParcelId,
        from: FirmId,
        to: FirmId,
        at: Place,
        reason: HandoverRefusal,
    },
    #[serde(rename = "handover.postage_set")]
    HandoverPostageSet {
        firm: FirmId,
        city: CityId,
        enabled: bool,
    },
    #[serde(rename = "trust.changed")]
    TrustChanged {
        firm: FirmId,
        country: CountryId,
        change: i32,
        reason: TrustReason,
    },
    /// A firm could not pay; the debt waits (Entscheidung 66).
    #[serde(rename = "debt.opened")]
    DebtOpened {
        debt: DebtId,
        debtor: Account,
        creditor: Account,
        amount: Cents,
        reason: MoneyReason,
    },
    #[serde(rename = "debt.settled")]
    DebtSettled {
        debt: DebtId,
        debtor: Account,
        creditor: Account,
        amount: Cents,
        reason: MoneyReason,
    },
    #[serde(rename = "build.opening_removed")]
    BuildOpeningRemoved { site: SiteId, opening: OpeningId },
    #[serde(rename = "build.yard_removed")]
    BuildYardRemoved { site: SiteId, yard: YardId },
    #[serde(rename = "build.floor_removed")]
    BuildFloorRemoved { site: SiteId, floor: FloorNo },
    #[serde(rename = "template.deleted")]
    TemplateDeleted { template: TemplateId },
    #[serde(rename = "template.applied")]
    TemplateApplied {
        on: BuildOn,
        template: TemplateId,
        parts: u32,
    },
    #[serde(rename = "state_aid.granted")]
    StateAidGranted {
        country: CountryId,
        firm: FirmId,
        amount: Cents,
        cash_before: Cents,
    },
    #[serde(rename = "firm.liquidated")]
    FirmLiquidated { firm: FirmId, country: CountryId },
    /// The state post of a country was wound up; its market is open.
    #[serde(rename = "market.opened")]
    MarketOpened { country: CountryId },
    #[serde(rename = "auction.opened")]
    AuctionOpened {
        lot: AuctionLotId,
        asset: AuctionAsset,
        min_bid: Cents,
        closes: Tick,
    },
    #[serde(rename = "auction.bid_placed")]
    AuctionBidPlaced {
        lot: AuctionLotId,
        firm: FirmId,
        amount: Cents,
    },
    #[serde(rename = "auction.sold")]
    AuctionSold {
        lot: AuctionLotId,
        buyer: FirmId,
        amount: Cents,
    },
    #[serde(rename = "auction.unsold")]
    AuctionUnsold { lot: AuctionLotId },
    #[serde(rename = "staff.dismissed")]
    StaffDismissed {
        citizen: CitizenId,
        firm: FirmId,
        reason: DismissReason,
    },
}

impl Event {
    /// The event name, e.g. `vehicle.purchased`.
    pub fn name(&self) -> &'static str {
        match self {
            Event::GameStarted { .. } => "game.started",
            Event::DayStarted { .. } => "day.started",
            Event::WeatherChanged { .. } => "weather.changed",
            Event::FirmFounded { .. } => "firm.founded",
            Event::MoneyTransferred { .. } => "money.transferred",
            Event::VehiclePurchased { .. } => "vehicle.purchased",
            Event::PriceTierChanged { .. } => "price.tier_changed",
            Event::LicenseBought { .. } => "license.bought",
            Event::LotBought { .. } => "lot.bought",
            Event::LicenseWarned { .. } => "license.warned",
            Event::LicenseRevoked { .. } => "license.revoked",
            Event::CitizenDeparted { .. } => "citizen.departed",
            Event::CitizenArrived { .. } => "citizen.arrived",
            Event::ParcelCreated { .. } => "parcel.created",
            Event::ParcelAccepted { .. } => "parcel.accepted",
            Event::ParcelAcceptRejected { .. } => "parcel.accept.rejected",
            Event::ParcelCollected { .. } => "parcel.collected",
            Event::ParcelScanned { .. } => "parcel.scanned",
            Event::ParcelMissorted { .. } => "parcel.missorted",
            Event::ParcelSorted { .. } => "parcel.sorted",
            Event::ParcelDelivered { .. } => "parcel.delivered",
            Event::ParcelDropped { .. } => "parcel.dropped",
            Event::ParcelStolen { .. } => "parcel.stolen",
            Event::ParcelDamaged { .. } => "parcel.damaged",
            Event::ParcelReturned { .. } => "parcel.returned",
            Event::ParcelLost { .. } => "parcel.lost",
            Event::UnitClosed { .. } => "unit.closed",
            Event::UnitLoaded { .. } => "unit.loaded",
            Event::UnitUnloaded { .. } => "unit.unloaded",
            Event::TourStarted { .. } => "tour.started",
            Event::TourStopDone { .. } => "tour.stop_done",
            Event::TourEnded { .. } => "tour.ended",
            Event::LineDeparted { .. } => "line.departed",
            Event::LineArrived { .. } => "line.arrived",
            Event::VoyageDeparted { .. } => "voyage.departed",
            Event::VoyageArrived { .. } => "voyage.arrived",
            Event::CustomsArrived { .. } => "customs.arrived",
            Event::CustomsCleared { .. } => "customs.cleared",
            Event::CustomsSeized { .. } => "customs.seized",
            Event::HandoverDone { .. } => "handover.done",
            Event::LoyaltyChanged { .. } => "loyalty.changed",
            Event::BuildWallBuilt { .. } => "build.wall_built",
            Event::BuildWallRemoved { .. } => "build.wall_removed",
            Event::BuildRoomChanged { .. } => "build.room_changed",
            Event::BuildOpeningBuilt { .. } => "build.opening_built",
            Event::BuildFloorAdded { .. } => "build.floor_added",
            Event::BuildYardBuilt { .. } => "build.yard_built",
            Event::BuildFloorHeightChanged { .. } => "build.floor_height_changed",
            Event::SiteFitted { .. } => "site.fitted",
            Event::SiteRented { .. } => "site.rented",
            Event::SiteClosed { .. } => "site.closed",
            Event::RouteChanged { .. } => "route.changed",
            Event::LineChanged { .. } => "line.changed",
            Event::SortplanChanged { .. } => "sortplan.changed",
            Event::SlotBooked { .. } => "slot.booked",
            Event::ContractOffered { .. } => "contract.offered",
            Event::ContractAccepted { .. } => "contract.accepted",
            Event::HandoverAgreed { .. } => "handover.agreed",
            Event::StaffHired { .. } => "staff.hired",
            Event::GridPartPlaced { .. } => "grid.part_placed",
            Event::GridPartRemoved { .. } => "grid.part_removed",
            Event::GridPartRotated { .. } => "grid.part_rotated",
            Event::GridPartMoved { .. } => "grid.part_moved",
            Event::GridLineDrawn { .. } => "grid.line_drawn",
            Event::GridBlueprintApplied { .. } => "grid.blueprint_applied",
            Event::FirmBrandChanged { .. } => "firm.brand_changed",
            Event::SitePainted { .. } => "site.painted",
            Event::SiteTemplateSaved { .. } => "site.template_saved",
            Event::BuildConfirmed { .. } => "build.confirmed",
            Event::BuildCancelled { .. } => "build.cancelled",
            Event::SiteHoursSet { .. } => "site.hours_set",
            Event::StaffReleased { .. } => "staff.released",
            Event::SiteClosing { .. } => "site.closing",
            Event::SiteRolesChanged { .. } => "site.roles_changed",
            Event::CounterQueueLeft { .. } => "counter.queue_left",
            Event::TourHeld { .. } => "tour.held",
            Event::ParcelReadyForPickup { .. } => "parcel.ready_for_pickup",
            Event::ParcelBackInStore { .. } => "parcel.back_in_store",
            Event::UnitOpened { .. } => "unit.opened",
            Event::LineCancelled { .. } => "line.cancelled",
            Event::LineReliefSent { .. } => "line.relief_sent",
            Event::LineRemoved { .. } => "line.removed",
            Event::UnitShortage { .. } => "unit.shortage",
            Event::RouteUnreachable { .. } => "route.unreachable",
            Event::TerminalCraneStopped { .. } => "terminal.crane_stopped",
            Event::TerminalCraneResumed { .. } => "terminal.crane_resumed",
            Event::UnitLeftBehind { .. } => "unit.left_behind",
            Event::ContractWithdrawn { .. } => "contract.withdrawn",
            Event::ContractExpired { .. } => "contract.expired",
            Event::ContractFulfilled { .. } => "contract.fulfilled",
            Event::ContractBreached { .. } => "contract.breached",
            Event::ContractCancelled { .. } => "contract.cancelled",
            Event::HandoverProposed { .. } => "handover.proposed",
            Event::HandoverCancelled { .. } => "handover.cancelled",
            Event::HandoverEnded { .. } => "handover.ended",
            Event::HandoverRejected { .. } => "handover.rejected",
            Event::HandoverPostageSet { .. } => "handover.postage_set",
            Event::TrustChanged { .. } => "trust.changed",
            Event::DebtOpened { .. } => "debt.opened",
            Event::DebtSettled { .. } => "debt.settled",
            Event::BuildOpeningRemoved { .. } => "build.opening_removed",
            Event::BuildYardRemoved { .. } => "build.yard_removed",
            Event::BuildFloorRemoved { .. } => "build.floor_removed",
            Event::TemplateDeleted { .. } => "template.deleted",
            Event::TemplateApplied { .. } => "template.applied",
            Event::StateAidGranted { .. } => "state_aid.granted",
            Event::FirmLiquidated { .. } => "firm.liquidated",
            Event::MarketOpened { .. } => "market.opened",
            Event::AuctionOpened { .. } => "auction.opened",
            Event::AuctionBidPlaced { .. } => "auction.bid_placed",
            Event::AuctionSold { .. } => "auction.sold",
            Event::AuctionUnsold { .. } => "auction.unsold",
            Event::StaffDismissed { .. } => "staff.dismissed",
        }
    }
}

/// An event with its id, tick and cause.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventEnvelope {
    pub id: EventId,
    pub tick: Tick,
    pub cause: Cause,
    pub event: Event,
}
