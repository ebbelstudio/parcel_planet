//! Commands: the only way to change the game state.

use crate::chain::{
    BrandStyle, BuildOn, ChuteAssignment, ContractLeg, ContractUnit, Departure, GridPoint,
    PaintScope, PartCell, RentKind, Shift, TimeWindow, TourStop, TransportMode,
};
use crate::event::EventEnvelope;
use crate::ids::*;
use crate::reject::Reject;
use crate::units::Cents;
use crate::units::Tick;
use serde::{Deserialize, Serialize};

/// Version of the command format. Bump it when a command changes shape and
/// add a converter so old replays stay readable.
pub const COMMAND_VERSION: u16 = 1;

/// A service a firm sets a price for: a parcel tier or an add-on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceRef {
    Parcel(ParcelTierId),
    AddOn(AddOnId),
}

/// One rectangle of a lot in whole metres on the building grid of its
/// city: `x_m` east and `y_m` north of the city's grid origin, `w_m` wide
/// (east) and `h_m` high (north). Lots follow grid rows and columns and
/// never turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LotRect {
    pub x_m: i32,
    pub y_m: i32,
    pub w_m: u32,
    pub h_m: u32,
}

/// A game command. Names follow `<area>.<verb>`. Every command is something
/// a human could trigger in the user interface; AI players get no extras.
///
/// JSON form: `{"vehicle.buy": {"model": "postvan_a"}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Buy a new vehicle of a model from its manufacturer.
    #[serde(rename = "vehicle.buy")]
    VehicleBuy { model: VehicleModelId },
    /// Choose one of the fixed price tiers for a service.
    #[serde(rename = "price.set_tier")]
    PriceSetTier {
        service: ServiceRef,
        tier: PriceTierId,
    },
    /// Buy the postal licence of a country whose state post is gone.
    #[serde(rename = "license.buy")]
    LicenseBuy { country: CountryId },
    /// Buy land: one or more joined rectangles on the building grid of a
    /// city. `lot.preview` gives valid rectangles.
    #[serde(rename = "lot.buy")]
    LotBuy { city: CityId, rects: Vec<LotRect> },

    // ----- shipment chain (docs/specs/sendungskette.md) -----
    // Names, fields and owners are the contract of track 0; the bodies live
    // in `crates/sim/src/chain/` (owner table `chain::OWNERS`).
    /// Draw a wall piece between two grid points (0, 45 or 90 degrees).
    #[serde(rename = "build.wall")]
    BuildWall {
        on: BuildOn,
        floor: FloorNo,
        from: GridPoint,
        to: GridPoint,
        kind: WallKindId,
    },
    #[serde(rename = "build.remove_wall")]
    BuildRemoveWall { wall: WallId },
    #[serde(rename = "build.room_kind")]
    BuildRoomKind { room: RoomId, kind: RoomKindId },
    /// Opening at `at_m` metres from the start of the wall piece.
    #[serde(rename = "build.opening")]
    BuildOpening {
        wall: WallId,
        at_m: u16,
        kind: OpeningKindId,
    },
    /// Add a floor on top of a site.
    #[serde(rename = "build.floor")]
    BuildFloor { site: SiteId },
    #[serde(rename = "build.yard")]
    BuildYard {
        on: BuildOn,
        rect: LotRect,
        kind: YardKindId,
    },
    #[serde(rename = "build.floor_height")]
    BuildFloorHeight {
        site: SiteId,
        floor: FloorNo,
        height_m: u8,
    },
    /// Fit out an acceptance point by itself (whole site or one room).
    #[serde(rename = "site.auto_fit")]
    SiteAutoFit { site: SiteId, room: Option<RoomId> },
    #[serde(rename = "site.rent")]
    SiteRent {
        building: BuildingId,
        kind: RentKind,
    },
    #[serde(rename = "site.close")]
    SiteClose { site: SiteId },
    /// Set the stop list of a tour.
    #[serde(rename = "route.set")]
    RouteSet { tour: TourId, stops: Vec<TourStop> },
    /// Create (`line` none) or change a line with its timetable.
    #[serde(rename = "line.set")]
    LineSet {
        line: Option<LineId>,
        from: SiteId,
        to: SiteId,
        mode: TransportMode,
        departures: Vec<Departure>,
        cutoff_minutes: u16,
        vehicle: Option<VehicleId>,
        driver: Option<CitizenId>,
    },
    #[serde(rename = "sortplan.set")]
    SortplanSet {
        site: SiteId,
        chutes: Vec<ChuteAssignment>,
    },
    /// Book places on a public ship, train or plane.
    #[serde(rename = "slot.book")]
    SlotBook {
        mode: TransportMode,
        voyage: VoyageId,
        slots: u16,
    },
    #[serde(rename = "contract.offer")]
    ContractOffer {
        leg: ContractLeg,
        window: TimeWindow,
        unit: ContractUnit,
        parcels: u32,
        payment: Cents,
        penalty_late: Cents,
        penalty_lost: Cents,
        penalty_damaged: Cents,
    },
    #[serde(rename = "contract.accept")]
    ContractAccept { contract: ContractId },
    /// Fixed rate per shipment handed over to `partner`; one direction
    /// only (this firm hands over to `partner`).
    #[serde(rename = "handover.agree")]
    HandoverAgree {
        partner: FirmId,
        rate: Cents,
        penalty_lost: Cents,
        penalty_late: Cents,
        notice_days: u16,
    },
    /// Hire staff for a site; the shift plan places them (Entscheidung 22).
    #[serde(rename = "staff.hire")]
    StaffHire { site: SiteId, count: u16 },
    #[serde(rename = "grid.place")]
    GridPlace {
        site: SiteId,
        part: GridPartId,
        at: PartCell,
        quarter_turns: u8,
    },
    #[serde(rename = "grid.remove")]
    GridRemove { site: SiteId, part: PartNo },
    #[serde(rename = "grid.rotate")]
    GridRotate { site: SiteId, part: PartNo },
    #[serde(rename = "grid.move")]
    GridMove {
        site: SiteId,
        part: PartNo,
        to: PartCell,
    },
    #[serde(rename = "grid.draw_line")]
    GridDrawLine {
        site: SiteId,
        part: GridPartId,
        from: PartCell,
        to: PartCell,
    },
    #[serde(rename = "grid.apply_blueprint")]
    GridApplyBlueprint {
        site: SiteId,
        blueprint: BlueprintId,
        at: PartCell,
        quarter_turns: u8,
    },
    /// Colour only or colour with logo; colour as 0xRRGGBB.
    #[serde(rename = "firm.set_brand")]
    FirmSetBrand { style: BrandStyle, color_rgb: u32 },
    #[serde(rename = "site.set_paint")]
    SiteSetPaint { site: SiteId, scope: PaintScope },
    #[serde(rename = "site.save_template")]
    SiteSaveTemplate { site: SiteId, name: String },
    /// Pay for the draft of the build session on a site or lot and build it.
    #[serde(rename = "build.confirm")]
    BuildConfirm { on: BuildOn },
    /// Throw the draft of the build session away; nothing is paid.
    #[serde(rename = "build.cancel")]
    BuildCancel { on: BuildOn },
    /// Opening hours of a counter, shop or locker.
    #[serde(rename = "site.set_hours")]
    SiteSetHours { site: SiteId, hours: Vec<Shift> },
    // contract addendum 1
    /// Withdraw an own contract nobody has accepted yet.
    #[serde(rename = "contract.withdraw")]
    ContractWithdraw { contract: ContractId },
    /// Give notice on a standing agreement; it ends after its notice days.
    #[serde(rename = "handover.cancel")]
    HandoverCancel { agreement: AgreementId },
    /// Hand shipments for this city to the state post at postage (Entscheidung 73).
    #[serde(rename = "handover.allow_postage")]
    HandoverAllowPostage { city: CityId, enabled: bool },
    #[serde(rename = "line.remove")]
    LineRemove { line: LineId },
    #[serde(rename = "build.remove_opening")]
    BuildRemoveOpening { site: SiteId, opening: OpeningId },
    #[serde(rename = "build.remove_yard")]
    BuildRemoveYard { site: SiteId, yard: YardId },
    /// Remove the top floor of a site.
    #[serde(rename = "build.remove_floor")]
    BuildRemoveFloor { site: SiteId },
    #[serde(rename = "template.delete")]
    TemplateDelete { template: TemplateId },
    /// Put an own template on a site or lot (into the draft).
    #[serde(rename = "template.apply")]
    TemplateApply {
        on: BuildOn,
        template: TemplateId,
        at: PartCell,
        quarter_turns: u8,
        mirror: bool,
    },
    #[serde(rename = "auction.bid")]
    AuctionBid { lot: AuctionLotId, amount: Cents },
}

impl Command {
    /// The command name, e.g. `vehicle.buy`.
    pub fn name(&self) -> &'static str {
        match self {
            Command::VehicleBuy { .. } => "vehicle.buy",
            Command::PriceSetTier { .. } => "price.set_tier",
            Command::LicenseBuy { .. } => "license.buy",
            Command::LotBuy { .. } => "lot.buy",
            Command::BuildWall { .. } => "build.wall",
            Command::BuildRemoveWall { .. } => "build.remove_wall",
            Command::BuildRoomKind { .. } => "build.room_kind",
            Command::BuildOpening { .. } => "build.opening",
            Command::BuildFloor { .. } => "build.floor",
            Command::BuildYard { .. } => "build.yard",
            Command::BuildFloorHeight { .. } => "build.floor_height",
            Command::SiteAutoFit { .. } => "site.auto_fit",
            Command::SiteRent { .. } => "site.rent",
            Command::SiteClose { .. } => "site.close",
            Command::RouteSet { .. } => "route.set",
            Command::LineSet { .. } => "line.set",
            Command::SortplanSet { .. } => "sortplan.set",
            Command::SlotBook { .. } => "slot.book",
            Command::ContractOffer { .. } => "contract.offer",
            Command::ContractAccept { .. } => "contract.accept",
            Command::HandoverAgree { .. } => "handover.agree",
            Command::StaffHire { .. } => "staff.hire",
            Command::GridPlace { .. } => "grid.place",
            Command::GridRemove { .. } => "grid.remove",
            Command::GridRotate { .. } => "grid.rotate",
            Command::GridMove { .. } => "grid.move",
            Command::GridDrawLine { .. } => "grid.draw_line",
            Command::GridApplyBlueprint { .. } => "grid.apply_blueprint",
            Command::FirmSetBrand { .. } => "firm.set_brand",
            Command::SiteSetPaint { .. } => "site.set_paint",
            Command::SiteSaveTemplate { .. } => "site.save_template",
            Command::BuildConfirm { .. } => "build.confirm",
            Command::BuildCancel { .. } => "build.cancel",
            Command::SiteSetHours { .. } => "site.set_hours",
            Command::ContractWithdraw { .. } => "contract.withdraw",
            Command::HandoverCancel { .. } => "handover.cancel",
            Command::HandoverAllowPostage { .. } => "handover.allow_postage",
            Command::LineRemove { .. } => "line.remove",
            Command::BuildRemoveOpening { .. } => "build.remove_opening",
            Command::BuildRemoveYard { .. } => "build.remove_yard",
            Command::BuildRemoveFloor { .. } => "build.remove_floor",
            Command::TemplateDelete { .. } => "template.delete",
            Command::TemplateApply { .. } => "template.apply",
            Command::AuctionBid { .. } => "auction.bid",
        }
    }

    /// True for the commands of the shipment chain (`chain::OWNERS`).
    pub fn is_chain(&self) -> bool {
        crate::chain::owner(self.name()).is_some()
    }
}

/// A command with its sender and ordering data.
///
/// Commands run only at the start of a tick, ordered by tick, then firm,
/// then arrival number (`seq`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandEnvelope {
    pub version: u16,
    pub tick: Tick,
    pub firm: FirmId,
    /// Arrival number assigned by the server. Unique per game.
    pub seq: u64,
    pub command: Command,
}

impl CommandEnvelope {
    /// Ordering key: tick, firm, arrival number.
    pub fn order_key(&self) -> (Tick, FirmId, u64) {
        (self.tick, self.firm, self.seq)
    }
}

/// Result of a command: either the events it caused or a rejection.
/// A rejection is a normal result, never a crash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandOutcome {
    Accepted { events: Vec<EventEnvelope> },
    Rejected { reject: Reject },
}

impl CommandOutcome {
    pub fn is_accepted(&self) -> bool {
        matches!(self, CommandOutcome::Accepted { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_json_shape() {
        let cmd = Command::VehicleBuy {
            model: VehicleModelId::new("postvan_a").unwrap(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert_eq!(json, r#"{"vehicle.buy":{"model":"postvan_a"}}"#);
        let back: Command = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cmd);
        assert_eq!(back.name(), "vehicle.buy");
    }

    #[test]
    fn command_binary_roundtrip() {
        let env = CommandEnvelope {
            version: COMMAND_VERSION,
            tick: Tick(42),
            firm: FirmId(1),
            seq: 3,
            command: Command::PriceSetTier {
                service: ServiceRef::Parcel(ParcelTierId::new("xs").unwrap()),
                tier: PriceTierId::new("cheap").unwrap(),
            },
        };
        let bytes = crate::to_binary(&env).unwrap();
        let back: CommandEnvelope = crate::from_binary(&bytes).unwrap();
        assert_eq!(back, env);
    }

    /// 0-77: the binary form of the old commands stays the same (new
    /// variants only at the end).
    #[test]
    fn old_commands_keep_their_bytes() {
        let lot = Command::LotBuy {
            city: CityId(1),
            rects: vec![LotRect {
                x_m: 2,
                y_m: -1,
                w_m: 3,
                h_m: 4,
            }],
        };
        assert_eq!(crate::to_binary(&lot).unwrap(), [3, 1, 1, 4, 1, 3, 4]);
        let lic = Command::LicenseBuy {
            country: CountryId(2),
        };
        assert_eq!(crate::to_binary(&lic).unwrap(), [2, 2]);
    }
}
