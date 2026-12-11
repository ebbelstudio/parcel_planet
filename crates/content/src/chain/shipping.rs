//! Track H: the public shipping line, railway and airline with their
//! timetables and prices, the public handling at harbours, stations and
//! airports, and the wind that slows ships and stops cranes
//! (`balance/shipping.ron`).
//!
//! The public carriers serve every sea, rail and air edge of the long
//! distance network that joins two cities of the game. Their travel time is
//! the time of the edge (`world.network`); the vehicle values in
//! `content/vehicles/` only count for the firms' own ships later.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::chain::TransportMode;
use protocol::ids::{UnitKindId, VehicleModelId};
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/shipping.ron";

/// Minutes in a day: departures are minutes of the day.
const DAY_MINUTES: u16 = 24 * 60;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShippingBalance {
    /// One public carrier per mode other than road.
    pub carriers: Vec<PublicCarrier>,
    /// Public handling for firms without a terminal of their own.
    pub public_handling: PublicHandling,
    /// From this wind force (Beaufort) on, no crane starts a new lift and
    /// no ship leaves its port.
    pub crane_stop_bft: u8,
    /// From this wind force (Beaufort) on, a ship at sea is slowed down.
    pub ship_slow_bft: u8,
    /// Speed of a ship in such a wind, in permille of its normal speed.
    pub ship_slow_permille: u16,
    /// A ship reads the weather where it is every so many minutes.
    pub weather_every_minutes: u16,
    /// The weather of a ship at sea is read this far out from the port it
    /// left (first half of the trip) or is heading for (second half).
    pub sea_probe_m: u32,
    /// Trips are planned this many days ahead (`voyage.list`).
    pub plan_days: u16,
    /// Trips that arrived stay in `voyage.list` for this many days.
    pub keep_days: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicCarrier {
    pub mode: TransportMode,
    /// Ship of the public line: its deck load gives the places
    /// (`containers` in `content/vehicles/`). None for train and plane.
    #[serde(default)]
    pub vessel: Option<VehicleModelId>,
    /// Places of a train or plane without vehicle data; 0 with a vessel.
    #[serde(default)]
    pub slots: u16,
    /// Kinds of units a place takes (`content/units/`).
    pub units: Vec<UnitKindId>,
    /// Days of the week with departures, 0 = the first day of the game.
    pub weekdays: Vec<u8>,
    /// Departure times on those days, minutes after midnight.
    pub departure_minutes: Vec<u16>,
    /// Units must be in the yard this long before a departure.
    pub cutoff_minutes: u16,
    /// The ship, train or plane is at the quay this long before it leaves;
    /// cranes load it in that time.
    pub berth_minutes: u16,
    /// Price of one place.
    pub slot_base_cents: i64,
    /// Plus this much per started 100 km of the edge.
    pub slot_cents_per_100km: i64,
}

/// Handling for firms without a terminal of their own: a wait, a price
/// per unit and the lifts per hour of the public cranes, shared by all
/// firms in turn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicHandling {
    pub wait_minutes: u16,
    pub cents_per_unit: i64,
    pub lifts_per_hour: u16,
    /// Places in the public yard per harbour, station or airport.
    pub yard_spots: u16,
}

impl PublicCarrier {
    /// Places of one trip: the deck load of the vessel or `slots`.
    pub fn places(&self, c: &ContentSet) -> u16 {
        match &self.vessel {
            Some(v) => c
                .vehicles
                .get(v)
                .and_then(|v| v.containers)
                .map_or(0, |l| l.capacity() as u16),
            None => self.slots,
        }
    }

    /// Price of one place on an edge of `length_m`.
    pub fn slot_cents(&self, length_m: i64) -> i64 {
        let started = (length_m.max(0) + 99_999) / 100_000;
        self.slot_base_cents + self.slot_cents_per_100km * started
    }
}

impl ShippingBalance {
    pub fn carrier(&self, mode: TransportMode) -> Option<&PublicCarrier> {
        self.carriers.iter().find(|c| c.mode == mode)
    }
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> ShippingBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let s = &c.chain.shipping;
    let mut seen = Vec::new();
    for p in &s.carriers {
        if p.mode == TransportMode::Road {
            ctx.file_error(FILE, "carriers", "there is no public carrier on the road");
        }
        if seen.contains(&p.mode) {
            ctx.file_error(FILE, "carriers", format!("{:?} appears twice", p.mode));
        }
        seen.push(p.mode);
        match &p.vessel {
            Some(v) => match c.vehicles.get(v) {
                None => ctx.file_error(FILE, "vessel", format!("unknown vehicle {v}")),
                Some(veh) if veh.containers.is_none() => ctx.file_error(
                    FILE,
                    "vessel",
                    format!("vehicle {v} carries no containers"),
                ),
                Some(_) if p.slots != 0 => {
                    ctx.file_error(FILE, "slots", "a carrier with a vessel takes its places from it")
                }
                Some(_) => {}
            },
            None if p.slots == 0 => {
                ctx.file_error(FILE, "slots", "a carrier without a vessel needs places")
            }
            None => {}
        }
        if p.units.is_empty() {
            ctx.file_error(FILE, "units", "a carrier must take at least one kind of unit");
        }
        for u in &p.units {
            if !c.chain.units.contains_key(u) {
                ctx.file_error(FILE, "units", format!("unknown unit kind {u}"));
            }
        }
        if p.weekdays.is_empty() || p.weekdays.iter().any(|&d| d > 6) {
            ctx.file_error(FILE, "weekdays", "at least one day, each 0 to 6");
        }
        if p.departure_minutes.is_empty() || p.departure_minutes.iter().any(|&m| m >= DAY_MINUTES)
        {
            ctx.file_error(
                FILE,
                "departure_minutes",
                "at least one departure, each between 00:00 and 23:59",
            );
        }
        if p.berth_minutes == 0 || p.cutoff_minutes == 0 {
            ctx.file_error(FILE, "cutoff_minutes", "cut-off and berth time must be greater than 0");
        }
        if p.slot_base_cents < 0 || p.slot_cents_per_100km < 0 {
            ctx.file_error(FILE, "slot_cents_per_100km", "prices must not be negative");
        }
    }
    let h = &s.public_handling;
    if h.cents_per_unit < 0 {
        ctx.file_error(FILE, "public_handling", "price must not be negative");
    }
    if h.lifts_per_hour == 0 || h.yard_spots == 0 {
        ctx.file_error(FILE, "public_handling", "lifts per hour and yard spots must be greater than 0");
    }
    if s.crane_stop_bft == 0 || s.crane_stop_bft > 12 || s.ship_slow_bft == 0 || s.ship_slow_bft > 12 {
        ctx.file_error(FILE, "crane_stop_bft", "wind forces are 1 to 12 Beaufort");
    }
    if s.ship_slow_permille == 0 || s.ship_slow_permille > 1000 {
        ctx.file_error(FILE, "ship_slow_permille", "between 1 and 1000");
    }
    if s.weather_every_minutes == 0 || s.plan_days == 0 {
        ctx.file_error(FILE, "weather_every_minutes", "must be greater than 0");
    }
}

#[cfg(test)]
mod tests {
    use crate::{ContentSet, LoadOptions};
    use std::path::{Path, PathBuf};

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    /// Errors of a copy of the data with `balance/shipping.ron` changed.
    fn errors_with(name: &str, change: impl Fn(&str) -> String) -> Vec<crate::ContentError> {
        let root: PathBuf =
            std::env::temp_dir().join(format!("pp-shipping-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = crate::repo_root();
        for dir in ["content", "balance", "locales"] {
            copy_dir(&repo.join(dir), &root.join(dir));
        }
        let path = root.join(super::FILE);
        let text = std::fs::read_to_string(&path).unwrap();
        let changed = change(&text);
        assert_ne!(changed, text, "the change must apply");
        std::fs::write(&path, changed).unwrap();
        let out = match ContentSet::load(&root, &LoadOptions::default()) {
            Ok(_) => Vec::new(),
            Err(e) => e,
        };
        let _ = std::fs::remove_dir_all(&root);
        out
    }

    fn names_field(errors: &[crate::ContentError], field: &str) -> bool {
        errors.iter().any(|e| {
            e.file.as_path() == std::path::Path::new(super::FILE) && e.field.as_deref() == Some(field)
        })
    }

    // H-01, H-03
    #[test]
    fn repository_values_are_valid_and_ships_take_their_deck_load() {
        let c = ContentSet::load_repo_default().expect("content loads").content;
        let s = &c.chain.shipping;
        for mode in [
            protocol::chain::TransportMode::Sea,
            protocol::chain::TransportMode::Rail,
            protocol::chain::TransportMode::Air,
        ] {
            let carrier = s.carrier(mode).expect("a carrier per mode");
            assert!(carrier.places(&c) > 0);
        }
        let sea = s.carrier(protocol::chain::TransportMode::Sea).unwrap();
        let vessel = &c.vehicles[sea.vessel.as_ref().unwrap()];
        assert_eq!(
            u32::from(sea.places(&c)),
            vessel.containers.unwrap().capacity()
        );
    }

    // H-01
    #[test]
    fn broken_copies_name_file_and_field() {
        let e = errors_with("price", |t| t.replacen("slot_base_cents: 40_000", "slot_base_cents: -1", 1));
        assert!(names_field(&e, "slot_cents_per_100km"), "{e:?}");
        let e = errors_with("minute", |t| {
            t.replacen("departure_minutes: [", "departure_minutes: [1440, ", 1)
        });
        assert!(names_field(&e, "departure_minutes"), "{e:?}");
        let e = errors_with("vessel", |t| t.replacen("Some(\"ship_container_a\")", "Some(\"ship_nobody\")", 1));
        assert!(names_field(&e, "vessel"), "{e:?}");
    }

    #[test]
    fn a_place_costs_per_started_100_km() {
        let c = ContentSet::load_repo_default().unwrap().content;
        let rail = c
            .chain
            .shipping
            .carrier(protocol::chain::TransportMode::Rail)
            .unwrap();
        let base = rail.slot_base_cents;
        let per = rail.slot_cents_per_100km;
        assert_eq!(rail.slot_cents(0), base);
        assert_eq!(rail.slot_cents(1), base + per);
        assert_eq!(rail.slot_cents(100_000), base + per);
        assert_eq!(rail.slot_cents(100_001), base + 2 * per);
    }
}
