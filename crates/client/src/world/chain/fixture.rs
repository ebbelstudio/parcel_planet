//! Test data for the chain view (`--chain-fixture`, `chain.fixture`): the
//! answers of the chain queries in their field format, read instead of the
//! game while the simulation does not move shipments yet, plus the stage the
//! simulation will later describe itself (where the figures of the data
//! stand).
//!
//! Buildings and citizens of a fixture are aliases: building `n` is the n-th
//! house of the shown city that has a main door (by building id), so a
//! fixture stays valid when the town generator changes its ids. Citizen
//! aliases are drawn as figures of their own, standing at a door.

use std::collections::BTreeMap;
use std::path::Path;

use protocol::chain::{ParcelListView, SiteInfoView};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    /// Name of the data set (`t1_street`).
    pub name: String,
    /// Test world and seed the data set is written for.
    pub setup: String,
    pub seed: u64,
    #[serde(default)]
    pub stage: Stage,
    /// Answer of `parcel.list` without filters.
    pub parcels: ParcelListView,
    /// Answers of `site.info` for the sites on the stage; `building` is an alias.
    #[serde(default)]
    pub sites: Vec<SiteInfoView>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    /// Building alias -> index among the houses with a main door.
    #[serde(default)]
    pub buildings: BTreeMap<u32, usize>,
    /// Citizen alias -> where the figure stands.
    #[serde(default)]
    pub citizens: BTreeMap<u32, Spot>,
}

/// A place in front of a building's door.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    /// Building alias.
    pub building: u32,
    /// Sideways along the front, metres (right of the door seen from outside).
    #[serde(default)]
    pub side_m: f32,
    /// Turn of the figure from facing the street, degrees.
    #[serde(default)]
    pub turn_deg: f32,
}

impl Fixture {
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let f: Self = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        f.check()?;
        Ok(f)
    }

    /// Every alias a parcel or figure names must be on the stage.
    pub fn check(&self) -> Result<(), String> {
        use protocol::chain::Place;
        for (c, spot) in &self.stage.citizens {
            if !self.stage.buildings.contains_key(&spot.building) {
                return Err(format!("{}: citizen {c} stands at unknown building {}", self.name, spot.building));
            }
        }
        for site in &self.sites {
            if site.building.is_none_or(|b| !self.stage.buildings.contains_key(&b.0)) {
                return Err(format!("{}: site {:?} is not in a building on the stage", self.name, site.site));
            }
        }
        for row in &self.parcels.parcels {
            let ok = match row.at {
                Place::Doorstep(b) | Place::HouseMailbox(b) => self.stage.buildings.contains_key(&b.0),
                _ => true,
            };
            if !ok {
                return Err(format!("{}: parcel {} lies at a building that is not on the stage", self.name, row.parcel.0));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chain")
    }

    #[test]
    fn every_fixture_reads_and_checks() {
        let mut n = 0;
        for e in std::fs::read_dir(dir()).expect("fixture folder").flatten() {
            if e.path().extension().is_some_and(|x| x == "json") {
                let f = Fixture::read(&e.path()).unwrap_or_else(|err| panic!("{err}"));
                assert_eq!(Some(f.name.as_str()), e.path().file_stem().and_then(|s| s.to_str()));
                n += 1;
            }
        }
        assert!(n >= 3, "found {n} fixtures");
    }

    /// A site of a fixture must stand in a building of the stage.
    #[test]
    fn a_site_outside_the_stage_is_refused() {
        let mut f = Fixture::read(&dir().join("t3_counter.json")).expect("t3");
        assert!(!f.sites.is_empty() && f.sites[0].queue.len() >= 10, "t3 has a line of ten");
        f.sites[0].building = Some(protocol::ids::BuildingId(99));
        assert!(f.check().is_err());
    }
}
