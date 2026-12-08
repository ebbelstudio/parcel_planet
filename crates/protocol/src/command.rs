//! Commands: the only way to change the game state.

use crate::event::EventEnvelope;
use crate::ids::{AddOnId, CityId, CountryId, FirmId, ParcelTierId, PriceTierId, VehicleModelId};
use crate::reject::Reject;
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

/// The local raster of a lot on the chart of a city: origin in decimetres
/// east and north of the chart's centre, `deg` the compass heading of the
/// length axis (u). The width axis (v) points 90 degrees clockwise of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LotFrame {
    pub x_dm: i32,
    pub y_dm: i32,
    pub deg: u16,
}

/// One rectangle of a lot in its frame, in whole metres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LotRect {
    pub u_m: i32,
    pub v_m: i32,
    pub len_m: u32,
    pub wid_m: u32,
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
    /// Buy land: one or more joined rectangles in one frame on the chart
    /// of a city. `lot.preview` gives a valid frame and rectangles.
    #[serde(rename = "lot.buy")]
    LotBuy {
        city: CityId,
        frame: LotFrame,
        rects: Vec<LotRect>,
    },
}

impl Command {
    /// The command name, e.g. `vehicle.buy`.
    pub fn name(&self) -> &'static str {
        match self {
            Command::VehicleBuy { .. } => "vehicle.buy",
            Command::PriceSetTier { .. } => "price.set_tier",
            Command::LicenseBuy { .. } => "license.buy",
            Command::LotBuy { .. } => "lot.buy",
        }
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
}
