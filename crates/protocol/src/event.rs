//! Events: every consequence of a command or of the simulation itself.
//!
//! Other systems (UI toasts, sound, animation, statistics, self-checks) react
//! to events only, never to internal state changes.

use crate::command::ServiceRef;
use crate::ids::{
    LotId,
    BuildingId, CitizenId, CityId, CountryId, FirmId, ManufacturerId, PriceTierId, VehicleId,
    VehicleModelId,
};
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
