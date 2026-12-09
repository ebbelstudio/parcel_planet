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
}

impl RejectCode {
    pub const ALL: [RejectCode; 23] = [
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
