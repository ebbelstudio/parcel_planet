//! Typed ids. Every kind of object has its own id type, never a bare number.
//!
//! Runtime objects use numeric ids. Content entries use text ids made of
//! lowercase letters, digits and underscores (`postvan_a`).

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! numeric_id {
    ($(#[$meta:meta])* $name:ident, $inner:ty) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub $inner);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

numeric_id!(
    /// A company: player, AI competitor or state post.
    FirmId,
    u32
);
numeric_id!(
    /// A country (Staat) with its own state post, biome and resources.
    CountryId,
    u16
);
numeric_id!(
    /// A sea port at a coastal city.
    PortId,
    u16
);
numeric_id!(
    /// A single citizen of the world.
    CitizenId,
    u32
);
numeric_id!(
    /// A building on a plot: home, shop, workplace, authority.
    BuildingId,
    u32
);
numeric_id!(
    /// A city.
    CityId,
    u16
);
numeric_id!(
    /// A piece of land a firm bought with the lot tool.
    LotId,
    u32
);
numeric_id!(
    /// A vehicle. Vehicles are permanent objects and never disappear.
    VehicleId,
    u32
);
numeric_id!(
    /// A shipment (letter or parcel).
    ParcelId,
    u64
);

/// Error for a content id that breaks the naming rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidContentId(pub String);

impl fmt::Display for InvalidContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid content id {:?}: use a-z, 0-9 and _ only, starting with a letter",
            self.0
        )
    }
}

impl std::error::Error for InvalidContentId {}

/// True if `s` is a valid content id: starts with a lowercase letter, then
/// lowercase letters, digits or underscores.
pub fn is_valid_content_id(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

macro_rules! content_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            /// Create an id, checking the naming rule.
            pub fn new(s: impl Into<String>) -> Result<Self, InvalidContentId> {
                let s = s.into();
                if is_valid_content_id(&s) {
                    Ok(Self(s))
                } else {
                    Err(InvalidContentId(s))
                }
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

content_id!(
    /// A vehicle model from `content/vehicles/`.
    VehicleModelId
);
content_id!(
    /// A manufacturer from `content/manufacturers/`.
    ManufacturerId
);
content_id!(
    /// A building type from `content/buildings/`.
    BuildingTypeId
);
content_id!(
    /// A goods group from `content/goods/`.
    GoodsGroupId
);
content_id!(
    /// A parcel tier (letter, xs .. xl) from `content/parcels/`.
    ParcelTierId
);
content_id!(
    /// An add-on service (express, fragile, ...) from `content/parcels/`.
    AddOnId
);
content_id!(
    /// A price tier (cheap, normal, expensive) from `content/parcels/`.
    PriceTierId
);
content_id!(
    /// A game setup preset from `content/setups/`.
    SetupId
);
content_id!(
    /// A natural resource (wood, ore, ...) from `content/resources/`.
    ResourceId
);
content_id!(
    /// An industry that processes resources, from `content/industries/`.
    IndustryId
);
content_id!(
    /// A biome (temperate, arid, ...) from `content/biomes/`.
    BiomeId
);
content_id!(
    /// A part for the grid editors (conveyor, scanner, chute sorter, ...) from
    /// `content/grid_parts/`.
    GridPartId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_id_rule() {
        assert!(is_valid_content_id("postvan_a"));
        assert!(is_valid_content_id("xl"));
        assert!(!is_valid_content_id(""));
        assert!(!is_valid_content_id("Postvan"));
        assert!(!is_valid_content_id("post-van"));
        assert!(!is_valid_content_id("1van"));
        assert!(VehicleModelId::new("bad id").is_err());
    }

    #[test]
    fn numeric_ids_serialize_transparently() {
        assert_eq!(serde_json::to_string(&FirmId(7)).unwrap(), "7");
        assert_eq!(
            serde_json::to_string(&VehicleModelId::new("postvan_a").unwrap()).unwrap(),
            "\"postvan_a\""
        );
    }
}
