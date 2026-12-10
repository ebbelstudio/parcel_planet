//! Content data: everything that exists in the game is described in RON files
//! under `content/` and all balance values under `balance/`.
//!
//! Loading checks every file against its schema, value ranges and references
//! to other entries. The game only starts with error-free data. Every error
//! names file, line, entry and field.
//!
//! Spec: `docs/specs/content-daten.md`.
#![deny(clippy::float_arithmetic)]

pub mod assets;
pub mod chain;
pub mod building;
mod load;
pub mod types;

pub use load::{ContentError, LoadOptions, Severity};
pub use types::*;

use protocol::ids::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// All content and balance data of one game.
#[derive(Clone, Debug, Serialize)]
pub struct ContentSet {
    pub goods: BTreeMap<GoodsGroupId, GoodsGroup>,
    pub parcel_tiers: BTreeMap<ParcelTierId, ParcelTier>,
    pub add_ons: BTreeMap<AddOnId, AddOn>,
    pub price_tiers: BTreeMap<PriceTierId, PriceTier>,
    pub manufacturers: BTreeMap<ManufacturerId, Manufacturer>,
    pub vehicles: BTreeMap<VehicleModelId, Vehicle>,
    pub buildings: BTreeMap<BuildingTypeId, Building>,
    pub worldgen: BTreeMap<String, WorldGen>,
    pub setups: BTreeMap<SetupId, Setup>,
    pub grounds: BTreeMap<Ground, GroundType>,
    pub biomes: BTreeMap<BiomeId, Biome>,
    pub resources: BTreeMap<ResourceId, Resource>,
    pub industries: BTreeMap<IndustryId, Industry>,
    pub grid_parts: BTreeMap<GridPartId, GridPart>,
    /// Standard plots for blueprints, by id.
    pub standard_plots: BTreeMap<String, StandardPlot>,
    /// Data of the shipment chain, one module per track.
    pub chain: chain::ChainContent,
    /// Free building: room, wall and opening kinds, limits.
    pub building: building::BuildData,
    pub balance: Balance,
}

/// Result of loading: data plus warnings (errors abort loading).
pub struct Loaded {
    pub content: ContentSet,
    pub warnings: Vec<ContentError>,
}

impl ContentSet {
    /// Load and validate `content/` and `balance/` below `root`.
    pub fn load(root: &Path, options: &LoadOptions) -> Result<Loaded, Vec<ContentError>> {
        load::load(root, options)
    }

    /// Load from the repository root of this checkout (tests and tools).
    pub fn load_repo_default() -> Result<Loaded, Vec<ContentError>> {
        Self::load(&repo_root(), &LoadOptions::default())
    }

    /// Stable checksum of all data. A game stores it so it is clear which
    /// balance state a replay ran with.
    pub fn checksum(&self) -> u64 {
        protocol::hash::hash_value(self)
    }

    /// Every text key referenced by content data.
    pub fn text_keys(&self) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        for g in self.goods.values() {
            keys.insert(g.name_key.clone());
            keys.insert(g.desc_key.clone());
        }
        for t in self.parcel_tiers.values() {
            keys.insert(t.name_key.clone());
            keys.insert(t.example_key.clone());
        }
        for a in self.add_ons.values() {
            keys.insert(a.name_key.clone());
            keys.insert(a.desc_key.clone());
        }
        keys.extend(self.price_tiers.values().map(|t| t.name_key.clone()));
        keys.extend(self.manufacturers.values().map(|m| m.name_key.clone()));
        keys.extend(self.vehicles.values().map(|v| v.name_key.clone()));
        keys.extend(self.buildings.values().map(|b| b.name_key.clone()));
        keys.extend(self.setups.values().map(|s| s.name_key.clone()));
        keys.extend(self.grounds.values().map(|g| g.name_key.clone()));
        keys.extend(self.biomes.values().map(|b| b.name_key.clone()));
        keys.extend(self.resources.values().map(|r| r.name_key.clone()));
        keys.extend(self.industries.values().map(|i| i.name_key.clone()));
        keys.extend(self.balance.land.sites.iter().map(|s| s.name_key.clone()));
        keys.extend(self.standard_plots.values().map(|p| p.name_key.clone()));
        keys.extend(self.building.text_keys());
        for p in self.grid_parts.values() {
            keys.insert(p.name_key.clone());
            keys.insert(p.desc_key.clone());
        }
        keys.extend(self.chain.text_keys());
        keys
    }

    /// Price of a service for a price tier, in cents.
    pub fn base_price(&self, tier: &ParcelTierId) -> Option<i64> {
        self.balance
            .prices
            .base_price_cents
            .iter()
            .find(|(t, _)| t == tier)
            .map(|(_, p)| *p)
    }
}

/// Data root of the game: the folder that holds `content/` and `balance/`.
///
/// Found at run time, not compiled in: all worktrees share one build
/// folder, so a compiled-in path could point into another worktree.
/// Order: `PP_ROOT`, then the current folder and its parents, then the
/// source folder this crate was built from.
pub fn repo_root() -> std::path::PathBuf {
    if let Some(root) = std::env::var_os("PP_ROOT") {
        return root.into();
    }
    let is_root = |p: &Path| p.join("content").is_dir() && p.join("balance").is_dir();
    if let Ok(cwd) = std::env::current_dir()
        && let Some(found) = cwd.ancestors().find(|p| is_root(p))
    {
        return found.to_path_buf();
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
