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
}

impl RejectCode {
    pub const ALL: [RejectCode; 75] = [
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
