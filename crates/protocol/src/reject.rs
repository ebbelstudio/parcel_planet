//! Rejections of commands: normal results with a fixed code and a text key.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// All rejection codes. The code text is `<command>.<reason>`, the text key
/// is derived from it (`reject-vehicle-buy-insufficient-funds`), so the
/// localization check can verify that every code has a text in every language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RejectCode {
    #[serde(rename = "command.unsupported_version")]
    UnsupportedVersion,
    #[serde(rename = "command.unknown_firm")]
    UnknownFirm,
    #[serde(rename = "vehicle.buy.unknown_model")]
    VehicleBuyUnknownModel,
    #[serde(rename = "vehicle.buy.not_available")]
    VehicleBuyNotAvailable,
    #[serde(rename = "vehicle.buy.insufficient_funds")]
    VehicleBuyInsufficientFunds,
    #[serde(rename = "price.set_tier.unknown_service")]
    PriceSetTierUnknownService,
    #[serde(rename = "price.set_tier.unknown_tier")]
    PriceSetTierUnknownTier,
    #[serde(rename = "license.buy.unknown_country")]
    LicenseBuyUnknownCountry,
    #[serde(rename = "license.buy.home_country")]
    LicenseBuyHomeCountry,
    #[serde(rename = "license.buy.market_closed")]
    LicenseBuyMarketClosed,
    #[serde(rename = "license.buy.already_licensed")]
    LicenseBuyAlreadyLicensed,
    #[serde(rename = "license.buy.locked")]
    LicenseBuyLocked,
    #[serde(rename = "license.buy.insufficient_funds")]
    LicenseBuyInsufficientFunds,
    #[serde(rename = "lot.buy.unknown_city")]
    LotBuyUnknownCity,
    #[serde(rename = "lot.buy.bad_shape")]
    LotBuyBadShape,
    #[serde(rename = "lot.buy.outside_map")]
    LotBuyOutsideMap,
    #[serde(rename = "lot.buy.seam")]
    LotBuySeam,
    #[serde(rename = "lot.buy.ice")]
    LotBuyIce,
    #[serde(rename = "lot.buy.water")]
    LotBuyWater,
    #[serde(rename = "lot.buy.blocked")]
    LotBuyBlocked,
    #[serde(rename = "lot.buy.no_country")]
    LotBuyNoCountry,
    #[serde(rename = "lot.buy.no_license")]
    LotBuyNoLicense,
    #[serde(rename = "lot.buy.insufficient_funds")]
    LotBuyInsufficientFunds,
    // ----- shipment chain (track 0; owner: the command they start with) -----
    #[serde(rename = "command.not_implemented")]
    NotImplemented,
    #[serde(rename = "command.unknown_site")]
    UnknownSite,
    #[serde(rename = "command.unknown_room")]
    UnknownRoom,
    #[serde(rename = "command.unknown_wall")]
    UnknownWall,
    #[serde(rename = "command.unknown_tour")]
    UnknownTour,
    #[serde(rename = "command.unknown_line")]
    UnknownLine,
    #[serde(rename = "command.unknown_voyage")]
    UnknownVoyage,
    #[serde(rename = "command.unknown_contract")]
    UnknownContract,
    #[serde(rename = "command.unknown_partner")]
    UnknownPartner,
    #[serde(rename = "command.unknown_part")]
    UnknownPart,
    #[serde(rename = "command.unknown_lot")]
    UnknownLot,
    #[serde(rename = "command.not_owner")]
    NotOwner,
    #[serde(rename = "build.wall.bad_angle")]
    BuildWallBadAngle,
    #[serde(rename = "build.wall.zero_length")]
    BuildWallZeroLength,
    #[serde(rename = "build.wall.not_own_ground")]
    BuildWallNotOwnGround,
    #[serde(rename = "build.wall.rented_hull")]
    BuildWallRentedHull,
    #[serde(rename = "build.wall.unknown_kind")]
    BuildWallUnknownKind,
    #[serde(rename = "build.wall.insufficient_funds")]
    BuildWallInsufficientFunds,
    #[serde(rename = "build.remove_wall.rented_hull")]
    BuildRemoveWallRentedHull,
    #[serde(rename = "build.room_kind.unknown_kind")]
    BuildRoomKindUnknownKind,
    #[serde(rename = "build.room_kind.insufficient_funds")]
    BuildRoomKindInsufficientFunds,
    #[serde(rename = "build.opening.outside_wall")]
    BuildOpeningOutsideWall,
    #[serde(rename = "build.opening.unknown_kind")]
    BuildOpeningUnknownKind,
    #[serde(rename = "build.opening.rented_hull")]
    BuildOpeningRentedHull,
    #[serde(rename = "build.opening.insufficient_funds")]
    BuildOpeningInsufficientFunds,
    #[serde(rename = "build.floor.too_many_floors")]
    BuildFloorTooManyFloors,
    #[serde(rename = "build.floor.rented_hull")]
    BuildFloorRentedHull,
    #[serde(rename = "build.floor.insufficient_funds")]
    BuildFloorInsufficientFunds,
    #[serde(rename = "build.floor_height.out_of_range")]
    BuildFloorHeightOutOfRange,
    #[serde(rename = "build.yard.not_own_ground")]
    BuildYardNotOwnGround,
    #[serde(rename = "build.yard.unknown_kind")]
    BuildYardUnknownKind,
    #[serde(rename = "build.yard.insufficient_funds")]
    BuildYardInsufficientFunds,
    #[serde(rename = "site.auto_fit.has_sorting")]
    SiteAutoFitHasSorting,
    #[serde(rename = "site.rent.not_for_rent")]
    SiteRentNotForRent,
    #[serde(rename = "site.rent.insufficient_funds")]
    SiteRentInsufficientFunds,
    #[serde(rename = "line.set.same_site")]
    LineSetSameSite,
    #[serde(rename = "sortplan.set.unknown_chute")]
    SortplanSetUnknownChute,
    #[serde(rename = "slot.book.no_free_slot")]
    SlotBookNoFreeSlot,
    #[serde(rename = "slot.book.insufficient_funds")]
    SlotBookInsufficientFunds,
    #[serde(rename = "contract.offer.bad_window")]
    ContractOfferBadWindow,
    #[serde(rename = "contract.accept.not_open")]
    ContractAcceptNotOpen,
    #[serde(rename = "handover.agree.self")]
    HandoverAgreeSelf,
    #[serde(rename = "staff.hire.post_taken")]
    StaffHirePostTaken,
    #[serde(rename = "staff.hire.insufficient_funds")]
    StaffHireInsufficientFunds,
    #[serde(rename = "grid.place.unknown_part")]
    GridPlaceUnknownPart,
    #[serde(rename = "grid.place.blocked")]
    GridPlaceBlocked,
    #[serde(rename = "grid.place.wrong_room")]
    GridPlaceWrongRoom,
    #[serde(rename = "grid.place.insufficient_funds")]
    GridPlaceInsufficientFunds,
    #[serde(rename = "grid.apply_blueprint.unknown_blueprint")]
    GridApplyBlueprintUnknownBlueprint,
    #[serde(rename = "build.confirm.no_draft")]
    BuildConfirmNoDraft,
    #[serde(rename = "build.confirm.insufficient_funds")]
    BuildConfirmInsufficientFunds,
    #[serde(rename = "site.set_hours.bad_hours")]
    SiteSetHoursBadHours,
    // contract addendum 1
    #[serde(rename = "command.firm_liquidated")]
    CommandFirmLiquidated,
    #[serde(rename = "command.unknown_agreement")]
    CommandUnknownAgreement,
    #[serde(rename = "command.unknown_template")]
    CommandUnknownTemplate,
    #[serde(rename = "command.unknown_opening")]
    CommandUnknownOpening,
    #[serde(rename = "command.unknown_yard")]
    CommandUnknownYard,
    #[serde(rename = "command.unknown_auction_lot")]
    CommandUnknownAuctionLot,
    #[serde(rename = "site.rent.taken")]
    SiteRentTaken,
    #[serde(rename = "site.rent.occupied")]
    SiteRentOccupied,
    #[serde(rename = "site.rent.unknown_building")]
    SiteRentUnknownBuilding,
    #[serde(rename = "site.rent.no_license")]
    SiteRentNoLicense,
    #[serde(rename = "site.close.not_your_site")]
    SiteCloseNotYourSite,
    #[serde(rename = "staff.hire.no_applicant")]
    StaffHireNoApplicant,
    #[serde(rename = "staff.hire.operator_post")]
    StaffHireOperatorPost,
    #[serde(rename = "staff.hire.not_your_site")]
    StaffHireNotYourSite,
    #[serde(rename = "site.set_hours.operator_hours")]
    SiteSetHoursOperatorHours,
    #[serde(rename = "site.set_hours.not_your_site")]
    SiteSetHoursNotYourSite,
    #[serde(rename = "route.set.unknown_stop")]
    RouteSetUnknownStop,
    #[serde(rename = "route.set.duplicate_stop")]
    RouteSetDuplicateStop,
    #[serde(rename = "route.set.unreachable_stop")]
    RouteSetUnreachableStop,
    #[serde(rename = "route.set.stop_done")]
    RouteSetStopDone,
    #[serde(rename = "sortplan.set.unknown_target")]
    SortplanSetUnknownTarget,
    #[serde(rename = "sortplan.set.no_sorting_role")]
    SortplanSetNoSortingRole,
    #[serde(rename = "line.set.unknown_site")]
    LineSetUnknownSite,
    #[serde(rename = "line.set.not_own_site")]
    LineSetNotOwnSite,
    #[serde(rename = "line.set.unknown_vehicle")]
    LineSetUnknownVehicle,
    #[serde(rename = "line.set.vehicle_unsuited")]
    LineSetVehicleUnsuited,
    #[serde(rename = "line.set.vehicle_busy")]
    LineSetVehicleBusy,
    #[serde(rename = "line.set.no_road")]
    LineSetNoRoad,
    #[serde(rename = "line.set.no_dock")]
    LineSetNoDock,
    #[serde(rename = "line.set.timetable_overlap")]
    LineSetTimetableOverlap,
    #[serde(rename = "line.set.bad_time")]
    LineSetBadTime,
    #[serde(rename = "line.set.no_departure")]
    LineSetNoDeparture,
    #[serde(rename = "line.set.mode_unavailable")]
    LineSetModeUnavailable,
    #[serde(rename = "line.set.shift_too_short")]
    LineSetShiftTooShort,
    #[serde(rename = "line.set.no_connection")]
    LineSetNoConnection,
    #[serde(rename = "slot.book.closed")]
    SlotBookClosed,
    #[serde(rename = "slot.book.invalid_count")]
    SlotBookInvalidCount,
    #[serde(rename = "slot.book.unit_not_allowed")]
    SlotBookUnitNotAllowed,
    #[serde(rename = "contract.offer.unknown_leg")]
    ContractOfferUnknownLeg,
    #[serde(rename = "contract.offer.invalid_amount")]
    ContractOfferInvalidAmount,
    #[serde(rename = "contract.offer.invalid_fee")]
    ContractOfferInvalidFee,
    #[serde(rename = "contract.offer.invalid_penalty")]
    ContractOfferInvalidPenalty,
    #[serde(rename = "contract.offer.window_passed")]
    ContractOfferWindowPassed,
    #[serde(rename = "contract.offer.cannot_pay")]
    ContractOfferCannotPay,
    #[serde(rename = "contract.accept.own_offer")]
    ContractAcceptOwnOffer,
    #[serde(rename = "contract.accept.already_taken")]
    ContractAcceptAlreadyTaken,
    #[serde(rename = "contract.accept.no_rights")]
    ContractAcceptNoRights,
    #[serde(rename = "contract.accept.limit_reached")]
    ContractAcceptLimitReached,
    #[serde(rename = "contract.accept.trust_too_low")]
    ContractAcceptTrustTooLow,
    #[serde(rename = "contract.withdraw.already_accepted")]
    ContractWithdrawAlreadyAccepted,
    #[serde(rename = "handover.agree.unknown_firm")]
    HandoverAgreeUnknownFirm,
    #[serde(rename = "handover.agree.invalid_rate")]
    HandoverAgreeInvalidRate,
    #[serde(rename = "handover.agree.invalid_penalty")]
    HandoverAgreeInvalidPenalty,
    #[serde(rename = "handover.agree.already_active")]
    HandoverAgreeAlreadyActive,
    #[serde(rename = "handover.cancel.unknown_agreement")]
    HandoverCancelUnknownAgreement,
    #[serde(rename = "build.wall.overlap")]
    BuildWallOverlap,
    #[serde(rename = "build.wall.unsupported")]
    BuildWallUnsupported,
    #[serde(rename = "build.remove_wall.room_in_use")]
    BuildRemoveWallRoomInUse,
    #[serde(rename = "build.remove_wall.supports_floor_above")]
    BuildRemoveWallSupportsFloorAbove,
    #[serde(rename = "build.floor.no_support")]
    BuildFloorNoSupport,
    #[serde(rename = "build.floor_height.rented_hull")]
    BuildFloorHeightRentedHull,
    #[serde(rename = "build.floor_height.parts_too_high")]
    BuildFloorHeightPartsTooHigh,
    #[serde(rename = "build.floor_height.insufficient_funds")]
    BuildFloorHeightInsufficientFunds,
    #[serde(rename = "build.opening.not_ground_floor")]
    BuildOpeningNotGroundFloor,
    #[serde(rename = "build.opening.on_diagonal")]
    BuildOpeningOnDiagonal,
    #[serde(rename = "build.opening.overlap")]
    BuildOpeningOverlap,
    #[serde(rename = "build.room_kind.rented_hull")]
    BuildRoomKindRentedHull,
    #[serde(rename = "build.yard.occupied")]
    BuildYardOccupied,
    #[serde(rename = "build.yard.rented_hull")]
    BuildYardRentedHull,
    #[serde(rename = "build.cancel.no_draft")]
    BuildCancelNoDraft,
    #[serde(rename = "grid.place.outside")]
    GridPlaceOutside,
    #[serde(rename = "grid.place.level")]
    GridPlaceLevel,
    #[serde(rename = "grid.apply_blueprint.checksum")]
    GridApplyBlueprintChecksum,
    #[serde(rename = "grid.apply_blueprint.version")]
    GridApplyBlueprintVersion,
    #[serde(rename = "grid.apply_blueprint.unknown_kind")]
    GridApplyBlueprintUnknownKind,
    #[serde(rename = "grid.apply_blueprint.conflict")]
    GridApplyBlueprintConflict,
    #[serde(rename = "site.auto_fit.not_empty")]
    SiteAutoFitNotEmpty,
    #[serde(rename = "site.auto_fit.too_small")]
    SiteAutoFitTooSmall,
    #[serde(rename = "site.auto_fit.room_kind")]
    SiteAutoFitRoomKind,
    #[serde(rename = "site.auto_fit.no_door")]
    SiteAutoFitNoDoor,
    #[serde(rename = "site.auto_fit.insufficient_funds")]
    SiteAutoFitInsufficientFunds,
    #[serde(rename = "site.save_template.empty")]
    SiteSaveTemplateEmpty,
    #[serde(rename = "auction.bid.insufficient_funds")]
    AuctionBidInsufficientFunds,
    #[serde(rename = "auction.bid.below_minimum")]
    AuctionBidBelowMinimum,
    #[serde(rename = "auction.bid.closed")]
    AuctionBidClosed,
    #[serde(rename = "auction.bid.unknown_lot")]
    AuctionBidUnknownLot,
}

impl RejectCode {
    pub const ALL: [RejectCode; 161] = [
        RejectCode::UnsupportedVersion,
        RejectCode::UnknownFirm,
        RejectCode::VehicleBuyUnknownModel,
        RejectCode::VehicleBuyNotAvailable,
        RejectCode::VehicleBuyInsufficientFunds,
        RejectCode::PriceSetTierUnknownService,
        RejectCode::PriceSetTierUnknownTier,
        RejectCode::LicenseBuyUnknownCountry,
        RejectCode::LicenseBuyHomeCountry,
        RejectCode::LicenseBuyMarketClosed,
        RejectCode::LicenseBuyAlreadyLicensed,
        RejectCode::LicenseBuyLocked,
        RejectCode::LicenseBuyInsufficientFunds,
        RejectCode::LotBuyUnknownCity,
        RejectCode::LotBuyBadShape,
        RejectCode::LotBuyOutsideMap,
        RejectCode::LotBuySeam,
        RejectCode::LotBuyIce,
        RejectCode::LotBuyWater,
        RejectCode::LotBuyBlocked,
        RejectCode::LotBuyNoCountry,
        RejectCode::LotBuyNoLicense,
        RejectCode::LotBuyInsufficientFunds,
        RejectCode::NotImplemented,
        RejectCode::UnknownSite,
        RejectCode::UnknownRoom,
        RejectCode::UnknownWall,
        RejectCode::UnknownTour,
        RejectCode::UnknownLine,
        RejectCode::UnknownVoyage,
        RejectCode::UnknownContract,
        RejectCode::UnknownPartner,
        RejectCode::UnknownPart,
        RejectCode::UnknownLot,
        RejectCode::NotOwner,
        RejectCode::BuildWallBadAngle,
        RejectCode::BuildWallZeroLength,
        RejectCode::BuildWallNotOwnGround,
        RejectCode::BuildWallRentedHull,
        RejectCode::BuildWallUnknownKind,
        RejectCode::BuildWallInsufficientFunds,
        RejectCode::BuildRemoveWallRentedHull,
        RejectCode::BuildRoomKindUnknownKind,
        RejectCode::BuildRoomKindInsufficientFunds,
        RejectCode::BuildOpeningOutsideWall,
        RejectCode::BuildOpeningUnknownKind,
        RejectCode::BuildOpeningRentedHull,
        RejectCode::BuildOpeningInsufficientFunds,
        RejectCode::BuildFloorTooManyFloors,
        RejectCode::BuildFloorRentedHull,
        RejectCode::BuildFloorInsufficientFunds,
        RejectCode::BuildFloorHeightOutOfRange,
        RejectCode::BuildYardNotOwnGround,
        RejectCode::BuildYardUnknownKind,
        RejectCode::BuildYardInsufficientFunds,
        RejectCode::SiteAutoFitHasSorting,
        RejectCode::SiteRentNotForRent,
        RejectCode::SiteRentInsufficientFunds,
        RejectCode::LineSetSameSite,
        RejectCode::SortplanSetUnknownChute,
        RejectCode::SlotBookNoFreeSlot,
        RejectCode::SlotBookInsufficientFunds,
        RejectCode::ContractOfferBadWindow,
        RejectCode::ContractAcceptNotOpen,
        RejectCode::HandoverAgreeSelf,
        RejectCode::StaffHirePostTaken,
        RejectCode::StaffHireInsufficientFunds,
        RejectCode::GridPlaceUnknownPart,
        RejectCode::GridPlaceBlocked,
        RejectCode::GridPlaceWrongRoom,
        RejectCode::GridPlaceInsufficientFunds,
        RejectCode::GridApplyBlueprintUnknownBlueprint,
        RejectCode::BuildConfirmNoDraft,
        RejectCode::BuildConfirmInsufficientFunds,
        RejectCode::SiteSetHoursBadHours,
        RejectCode::CommandFirmLiquidated,
        RejectCode::CommandUnknownAgreement,
        RejectCode::CommandUnknownTemplate,
        RejectCode::CommandUnknownOpening,
        RejectCode::CommandUnknownYard,
        RejectCode::CommandUnknownAuctionLot,
        RejectCode::SiteRentTaken,
        RejectCode::SiteRentOccupied,
        RejectCode::SiteRentUnknownBuilding,
        RejectCode::SiteRentNoLicense,
        RejectCode::SiteCloseNotYourSite,
        RejectCode::StaffHireNoApplicant,
        RejectCode::StaffHireOperatorPost,
        RejectCode::StaffHireNotYourSite,
        RejectCode::SiteSetHoursOperatorHours,
        RejectCode::SiteSetHoursNotYourSite,
        RejectCode::RouteSetUnknownStop,
        RejectCode::RouteSetDuplicateStop,
        RejectCode::RouteSetUnreachableStop,
        RejectCode::RouteSetStopDone,
        RejectCode::SortplanSetUnknownTarget,
        RejectCode::SortplanSetNoSortingRole,
        RejectCode::LineSetUnknownSite,
        RejectCode::LineSetNotOwnSite,
        RejectCode::LineSetUnknownVehicle,
        RejectCode::LineSetVehicleUnsuited,
        RejectCode::LineSetVehicleBusy,
        RejectCode::LineSetNoRoad,
        RejectCode::LineSetNoDock,
        RejectCode::LineSetTimetableOverlap,
        RejectCode::LineSetBadTime,
        RejectCode::LineSetNoDeparture,
        RejectCode::LineSetModeUnavailable,
        RejectCode::LineSetShiftTooShort,
        RejectCode::LineSetNoConnection,
        RejectCode::SlotBookClosed,
        RejectCode::SlotBookInvalidCount,
        RejectCode::SlotBookUnitNotAllowed,
        RejectCode::ContractOfferUnknownLeg,
        RejectCode::ContractOfferInvalidAmount,
        RejectCode::ContractOfferInvalidFee,
        RejectCode::ContractOfferInvalidPenalty,
        RejectCode::ContractOfferWindowPassed,
        RejectCode::ContractOfferCannotPay,
        RejectCode::ContractAcceptOwnOffer,
        RejectCode::ContractAcceptAlreadyTaken,
        RejectCode::ContractAcceptNoRights,
        RejectCode::ContractAcceptLimitReached,
        RejectCode::ContractAcceptTrustTooLow,
        RejectCode::ContractWithdrawAlreadyAccepted,
        RejectCode::HandoverAgreeUnknownFirm,
        RejectCode::HandoverAgreeInvalidRate,
        RejectCode::HandoverAgreeInvalidPenalty,
        RejectCode::HandoverAgreeAlreadyActive,
        RejectCode::HandoverCancelUnknownAgreement,
        RejectCode::BuildWallOverlap,
        RejectCode::BuildWallUnsupported,
        RejectCode::BuildRemoveWallRoomInUse,
        RejectCode::BuildRemoveWallSupportsFloorAbove,
        RejectCode::BuildFloorNoSupport,
        RejectCode::BuildFloorHeightRentedHull,
        RejectCode::BuildFloorHeightPartsTooHigh,
        RejectCode::BuildFloorHeightInsufficientFunds,
        RejectCode::BuildOpeningNotGroundFloor,
        RejectCode::BuildOpeningOnDiagonal,
        RejectCode::BuildOpeningOverlap,
        RejectCode::BuildRoomKindRentedHull,
        RejectCode::BuildYardOccupied,
        RejectCode::BuildYardRentedHull,
        RejectCode::BuildCancelNoDraft,
        RejectCode::GridPlaceOutside,
        RejectCode::GridPlaceLevel,
        RejectCode::GridApplyBlueprintChecksum,
        RejectCode::GridApplyBlueprintVersion,
        RejectCode::GridApplyBlueprintUnknownKind,
        RejectCode::GridApplyBlueprintConflict,
        RejectCode::SiteAutoFitNotEmpty,
        RejectCode::SiteAutoFitTooSmall,
        RejectCode::SiteAutoFitRoomKind,
        RejectCode::SiteAutoFitNoDoor,
        RejectCode::SiteAutoFitInsufficientFunds,
        RejectCode::SiteSaveTemplateEmpty,
        RejectCode::AuctionBidInsufficientFunds,
        RejectCode::AuctionBidBelowMinimum,
        RejectCode::AuctionBidClosed,
        RejectCode::AuctionBidUnknownLot,
    ];

    /// The code text, e.g. `vehicle.buy.insufficient_funds`.
    pub fn code(self) -> &'static str {
        match self {
            RejectCode::UnsupportedVersion => "command.unsupported_version",
            RejectCode::UnknownFirm => "command.unknown_firm",
            RejectCode::VehicleBuyUnknownModel => "vehicle.buy.unknown_model",
            RejectCode::VehicleBuyNotAvailable => "vehicle.buy.not_available",
            RejectCode::VehicleBuyInsufficientFunds => "vehicle.buy.insufficient_funds",
            RejectCode::PriceSetTierUnknownService => "price.set_tier.unknown_service",
            RejectCode::PriceSetTierUnknownTier => "price.set_tier.unknown_tier",
            RejectCode::LicenseBuyUnknownCountry => "license.buy.unknown_country",
            RejectCode::LicenseBuyHomeCountry => "license.buy.home_country",
            RejectCode::LicenseBuyMarketClosed => "license.buy.market_closed",
            RejectCode::LicenseBuyAlreadyLicensed => "license.buy.already_licensed",
            RejectCode::LicenseBuyLocked => "license.buy.locked",
            RejectCode::LicenseBuyInsufficientFunds => "license.buy.insufficient_funds",
            RejectCode::LotBuyUnknownCity => "lot.buy.unknown_city",
            RejectCode::LotBuyBadShape => "lot.buy.bad_shape",
            RejectCode::LotBuyOutsideMap => "lot.buy.outside_map",
            RejectCode::LotBuySeam => "lot.buy.seam",
            RejectCode::LotBuyIce => "lot.buy.ice",
            RejectCode::LotBuyWater => "lot.buy.water",
            RejectCode::LotBuyBlocked => "lot.buy.blocked",
            RejectCode::LotBuyNoCountry => "lot.buy.no_country",
            RejectCode::LotBuyNoLicense => "lot.buy.no_license",
            RejectCode::LotBuyInsufficientFunds => "lot.buy.insufficient_funds",
            RejectCode::NotImplemented => "command.not_implemented",
            RejectCode::UnknownSite => "command.unknown_site",
            RejectCode::UnknownRoom => "command.unknown_room",
            RejectCode::UnknownWall => "command.unknown_wall",
            RejectCode::UnknownTour => "command.unknown_tour",
            RejectCode::UnknownLine => "command.unknown_line",
            RejectCode::UnknownVoyage => "command.unknown_voyage",
            RejectCode::UnknownContract => "command.unknown_contract",
            RejectCode::UnknownPartner => "command.unknown_partner",
            RejectCode::UnknownPart => "command.unknown_part",
            RejectCode::UnknownLot => "command.unknown_lot",
            RejectCode::NotOwner => "command.not_owner",
            RejectCode::BuildWallBadAngle => "build.wall.bad_angle",
            RejectCode::BuildWallZeroLength => "build.wall.zero_length",
            RejectCode::BuildWallNotOwnGround => "build.wall.not_own_ground",
            RejectCode::BuildWallRentedHull => "build.wall.rented_hull",
            RejectCode::BuildWallUnknownKind => "build.wall.unknown_kind",
            RejectCode::BuildWallInsufficientFunds => "build.wall.insufficient_funds",
            RejectCode::BuildRemoveWallRentedHull => "build.remove_wall.rented_hull",
            RejectCode::BuildRoomKindUnknownKind => "build.room_kind.unknown_kind",
            RejectCode::BuildRoomKindInsufficientFunds => "build.room_kind.insufficient_funds",
            RejectCode::BuildOpeningOutsideWall => "build.opening.outside_wall",
            RejectCode::BuildOpeningUnknownKind => "build.opening.unknown_kind",
            RejectCode::BuildOpeningRentedHull => "build.opening.rented_hull",
            RejectCode::BuildOpeningInsufficientFunds => "build.opening.insufficient_funds",
            RejectCode::BuildFloorTooManyFloors => "build.floor.too_many_floors",
            RejectCode::BuildFloorRentedHull => "build.floor.rented_hull",
            RejectCode::BuildFloorInsufficientFunds => "build.floor.insufficient_funds",
            RejectCode::BuildFloorHeightOutOfRange => "build.floor_height.out_of_range",
            RejectCode::BuildYardNotOwnGround => "build.yard.not_own_ground",
            RejectCode::BuildYardUnknownKind => "build.yard.unknown_kind",
            RejectCode::BuildYardInsufficientFunds => "build.yard.insufficient_funds",
            RejectCode::SiteAutoFitHasSorting => "site.auto_fit.has_sorting",
            RejectCode::SiteRentNotForRent => "site.rent.not_for_rent",
            RejectCode::SiteRentInsufficientFunds => "site.rent.insufficient_funds",
            RejectCode::LineSetSameSite => "line.set.same_site",
            RejectCode::SortplanSetUnknownChute => "sortplan.set.unknown_chute",
            RejectCode::SlotBookNoFreeSlot => "slot.book.no_free_slot",
            RejectCode::SlotBookInsufficientFunds => "slot.book.insufficient_funds",
            RejectCode::ContractOfferBadWindow => "contract.offer.bad_window",
            RejectCode::ContractAcceptNotOpen => "contract.accept.not_open",
            RejectCode::HandoverAgreeSelf => "handover.agree.self",
            RejectCode::StaffHirePostTaken => "staff.hire.post_taken",
            RejectCode::StaffHireInsufficientFunds => "staff.hire.insufficient_funds",
            RejectCode::GridPlaceUnknownPart => "grid.place.unknown_part",
            RejectCode::GridPlaceBlocked => "grid.place.blocked",
            RejectCode::GridPlaceWrongRoom => "grid.place.wrong_room",
            RejectCode::GridPlaceInsufficientFunds => "grid.place.insufficient_funds",
            RejectCode::GridApplyBlueprintUnknownBlueprint => {
                "grid.apply_blueprint.unknown_blueprint"
            }
            RejectCode::BuildConfirmNoDraft => "build.confirm.no_draft",
            RejectCode::BuildConfirmInsufficientFunds => "build.confirm.insufficient_funds",
            RejectCode::SiteSetHoursBadHours => "site.set_hours.bad_hours",
            RejectCode::CommandFirmLiquidated => "command.firm_liquidated",
            RejectCode::CommandUnknownAgreement => "command.unknown_agreement",
            RejectCode::CommandUnknownTemplate => "command.unknown_template",
            RejectCode::CommandUnknownOpening => "command.unknown_opening",
            RejectCode::CommandUnknownYard => "command.unknown_yard",
            RejectCode::CommandUnknownAuctionLot => "command.unknown_auction_lot",
            RejectCode::SiteRentTaken => "site.rent.taken",
            RejectCode::SiteRentOccupied => "site.rent.occupied",
            RejectCode::SiteRentUnknownBuilding => "site.rent.unknown_building",
            RejectCode::SiteRentNoLicense => "site.rent.no_license",
            RejectCode::SiteCloseNotYourSite => "site.close.not_your_site",
            RejectCode::StaffHireNoApplicant => "staff.hire.no_applicant",
            RejectCode::StaffHireOperatorPost => "staff.hire.operator_post",
            RejectCode::StaffHireNotYourSite => "staff.hire.not_your_site",
            RejectCode::SiteSetHoursOperatorHours => "site.set_hours.operator_hours",
            RejectCode::SiteSetHoursNotYourSite => "site.set_hours.not_your_site",
            RejectCode::RouteSetUnknownStop => "route.set.unknown_stop",
            RejectCode::RouteSetDuplicateStop => "route.set.duplicate_stop",
            RejectCode::RouteSetUnreachableStop => "route.set.unreachable_stop",
            RejectCode::RouteSetStopDone => "route.set.stop_done",
            RejectCode::SortplanSetUnknownTarget => "sortplan.set.unknown_target",
            RejectCode::SortplanSetNoSortingRole => "sortplan.set.no_sorting_role",
            RejectCode::LineSetUnknownSite => "line.set.unknown_site",
            RejectCode::LineSetNotOwnSite => "line.set.not_own_site",
            RejectCode::LineSetUnknownVehicle => "line.set.unknown_vehicle",
            RejectCode::LineSetVehicleUnsuited => "line.set.vehicle_unsuited",
            RejectCode::LineSetVehicleBusy => "line.set.vehicle_busy",
            RejectCode::LineSetNoRoad => "line.set.no_road",
            RejectCode::LineSetNoDock => "line.set.no_dock",
            RejectCode::LineSetTimetableOverlap => "line.set.timetable_overlap",
            RejectCode::LineSetBadTime => "line.set.bad_time",
            RejectCode::LineSetNoDeparture => "line.set.no_departure",
            RejectCode::LineSetModeUnavailable => "line.set.mode_unavailable",
            RejectCode::LineSetShiftTooShort => "line.set.shift_too_short",
            RejectCode::LineSetNoConnection => "line.set.no_connection",
            RejectCode::SlotBookClosed => "slot.book.closed",
            RejectCode::SlotBookInvalidCount => "slot.book.invalid_count",
            RejectCode::SlotBookUnitNotAllowed => "slot.book.unit_not_allowed",
            RejectCode::ContractOfferUnknownLeg => "contract.offer.unknown_leg",
            RejectCode::ContractOfferInvalidAmount => "contract.offer.invalid_amount",
            RejectCode::ContractOfferInvalidFee => "contract.offer.invalid_fee",
            RejectCode::ContractOfferInvalidPenalty => "contract.offer.invalid_penalty",
            RejectCode::ContractOfferWindowPassed => "contract.offer.window_passed",
            RejectCode::ContractOfferCannotPay => "contract.offer.cannot_pay",
            RejectCode::ContractAcceptOwnOffer => "contract.accept.own_offer",
            RejectCode::ContractAcceptAlreadyTaken => "contract.accept.already_taken",
            RejectCode::ContractAcceptNoRights => "contract.accept.no_rights",
            RejectCode::ContractAcceptLimitReached => "contract.accept.limit_reached",
            RejectCode::ContractAcceptTrustTooLow => "contract.accept.trust_too_low",
            RejectCode::ContractWithdrawAlreadyAccepted => "contract.withdraw.already_accepted",
            RejectCode::HandoverAgreeUnknownFirm => "handover.agree.unknown_firm",
            RejectCode::HandoverAgreeInvalidRate => "handover.agree.invalid_rate",
            RejectCode::HandoverAgreeInvalidPenalty => "handover.agree.invalid_penalty",
            RejectCode::HandoverAgreeAlreadyActive => "handover.agree.already_active",
            RejectCode::HandoverCancelUnknownAgreement => "handover.cancel.unknown_agreement",
            RejectCode::BuildWallOverlap => "build.wall.overlap",
            RejectCode::BuildWallUnsupported => "build.wall.unsupported",
            RejectCode::BuildRemoveWallRoomInUse => "build.remove_wall.room_in_use",
            RejectCode::BuildRemoveWallSupportsFloorAbove => "build.remove_wall.supports_floor_above",
            RejectCode::BuildFloorNoSupport => "build.floor.no_support",
            RejectCode::BuildFloorHeightRentedHull => "build.floor_height.rented_hull",
            RejectCode::BuildFloorHeightPartsTooHigh => "build.floor_height.parts_too_high",
            RejectCode::BuildFloorHeightInsufficientFunds => "build.floor_height.insufficient_funds",
            RejectCode::BuildOpeningNotGroundFloor => "build.opening.not_ground_floor",
            RejectCode::BuildOpeningOnDiagonal => "build.opening.on_diagonal",
            RejectCode::BuildOpeningOverlap => "build.opening.overlap",
            RejectCode::BuildRoomKindRentedHull => "build.room_kind.rented_hull",
            RejectCode::BuildYardOccupied => "build.yard.occupied",
            RejectCode::BuildYardRentedHull => "build.yard.rented_hull",
            RejectCode::BuildCancelNoDraft => "build.cancel.no_draft",
            RejectCode::GridPlaceOutside => "grid.place.outside",
            RejectCode::GridPlaceLevel => "grid.place.level",
            RejectCode::GridApplyBlueprintChecksum => "grid.apply_blueprint.checksum",
            RejectCode::GridApplyBlueprintVersion => "grid.apply_blueprint.version",
            RejectCode::GridApplyBlueprintUnknownKind => "grid.apply_blueprint.unknown_kind",
            RejectCode::GridApplyBlueprintConflict => "grid.apply_blueprint.conflict",
            RejectCode::SiteAutoFitNotEmpty => "site.auto_fit.not_empty",
            RejectCode::SiteAutoFitTooSmall => "site.auto_fit.too_small",
            RejectCode::SiteAutoFitRoomKind => "site.auto_fit.room_kind",
            RejectCode::SiteAutoFitNoDoor => "site.auto_fit.no_door",
            RejectCode::SiteAutoFitInsufficientFunds => "site.auto_fit.insufficient_funds",
            RejectCode::SiteSaveTemplateEmpty => "site.save_template.empty",
            RejectCode::AuctionBidInsufficientFunds => "auction.bid.insufficient_funds",
            RejectCode::AuctionBidBelowMinimum => "auction.bid.below_minimum",
            RejectCode::AuctionBidClosed => "auction.bid.closed",
            RejectCode::AuctionBidUnknownLot => "auction.bid.unknown_lot",
        }
    }

    /// The localization key, e.g. `reject-vehicle-buy-insufficient-funds`.
    pub fn message_key(self) -> String {
        format!("reject-{}", self.code().replace(['.', '_'], "-"))
    }
}

/// Argument value for a rejection text. Numbers stay integers (money in cents).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgValue {
    Int(i64),
    Text(String),
}

impl From<i64> for ArgValue {
    fn from(v: i64) -> Self {
        ArgValue::Int(v)
    }
}

impl From<&str> for ArgValue {
    fn from(v: &str) -> Self {
        ArgValue::Text(v.to_string())
    }
}

impl From<String> for ArgValue {
    fn from(v: String) -> Self {
        ArgValue::Text(v)
    }
}

/// A rejected command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reject {
    pub code: RejectCode,
    pub message_key: String,
    /// Arguments for the text, e.g. `needed` and `available` amounts.
    pub args: BTreeMap<String, ArgValue>,
}

impl Reject {
    pub fn new(code: RejectCode) -> Self {
        Self {
            code,
            message_key: code.message_key(),
            args: BTreeMap::new(),
        }
    }

    pub fn arg(mut self, name: &str, value: impl Into<ArgValue>) -> Self {
        self.args.insert(name.to_string(), value.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_and_key_match_serde_name() {
        for code in RejectCode::ALL {
            let json = serde_json::to_string(&code).unwrap();
            assert_eq!(json, format!("\"{}\"", code.code()));
            assert!(code.message_key().starts_with("reject-"));
            assert!(!code.message_key().contains(['.', '_']));
        }
        assert_eq!(
            RejectCode::VehicleBuyInsufficientFunds.message_key(),
            "reject-vehicle-buy-insufficient-funds"
        );
    }
}
