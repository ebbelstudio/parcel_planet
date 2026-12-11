//! Track E: kinds of containers of the firms (`content/units/`): letter
//! crate, roll cage, container; and the values of sorting
//! (`balance/sorting.ron`). Containers are bundles of shipments, never
//! goods of customers.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::ids::UnitKindId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Deref;

pub const DIR: &str = "content/units";
pub const KIND: &str = "unit";
pub const SORTING_FILE: &str = "balance/sorting.ron";

/// Kinds of containers and the sorting values. Reads like the map of kinds
/// (`Deref`), so code that only needs the kinds iterates it directly.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Units {
    pub kinds: BTreeMap<UnitKindId, UnitKind>,
    pub sorting: SortingBalance,
}

impl Deref for Units {
    type Target = BTreeMap<UnitKindId, UnitKind>;
    fn deref(&self) -> &Self::Target {
        &self.kinds
    }
}

/// What a container may hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hold {
    /// Letters, counted against `letters`.
    Letters,
    /// Parcels, counted in cells.
    Parcels,
    /// Containers of this kind, counted in cells of their outside.
    Unit(UnitKindId),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitKind {
    pub id: UnitKindId,
    pub name_key: String,
    /// Short description for the player (tooltip).
    #[serde(default)]
    pub desc_key: Option<String>,
    /// Inside length, width and height.
    pub inner_mm: (u32, u32, u32),
    /// Outside length, width and height: the room it takes in another
    /// container, a shelf or a cargo space.
    pub outer_mm: (u32, u32, u32),
    /// Weight when empty.
    pub empty_g: u32,
    /// Floor space it takes where it stands, length and width.
    pub footprint_mm: (u32, u32),
    /// What it may hold.
    pub holds: Vec<Hold>,
    /// Letters it holds at most (only with `Hold::Letters`).
    #[serde(default)]
    pub letters: u32,
}

impl UnitKind {
    pub fn holds_letters(&self) -> bool {
        self.holds.contains(&Hold::Letters)
    }
    pub fn holds_parcels(&self) -> bool {
        self.holds.contains(&Hold::Parcels)
    }
    pub fn holds_unit(&self, kind: &UnitKindId) -> bool {
        self.holds.iter().any(|h| matches!(h, Hold::Unit(k) if k == kind))
    }
}

/// Values of sorting (`balance/sorting.ron`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SortingBalance {
    /// Edge of one cell of room in containers and cargo spaces. Parcel
    /// tiers and containers take whole cells, rounded up.
    pub cell_mm: u32,
    /// Share of parcels sent to a wrong chute while the chute sorter gets
    /// more than it can sort (open question 39).
    pub missort_permille_overload: u32,
    /// Share of parcels sent to a wrong chute without overload; prepared
    /// for build quality, starts at 0 (open question 39).
    pub missort_base_permille: u32,
    /// A message goes out when the empty containers of a kind at a site
    /// fall below this many.
    pub shortage_threshold: u32,
    /// Items that fit on one cell of belt (open question 44).
    pub belt_items_per_cell: u32,
    /// Parcels waiting at the end of one chute before it backs up.
    pub chute_items: u32,
    /// Seconds a shipment needs through one part at the least.
    pub part_seconds: u32,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> Units {
    let entries = ctx.read_entries::<UnitKind>(DIR);
    Units {
        kinds: ctx.index(KIND, entries, |u| u.id.clone()),
        sorting: ctx.read_single(SORTING_FILE).map(|(v, _)| v).unwrap_or_default(),
    }
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let units = &c.chain.units;
    for u in units.values() {
        let id = u.id.as_str();
        let (l, w, h) = u.inner_mm;
        if l == 0 || w == 0 || h == 0 {
            ctx.entry_error(KIND, id, "inner_mm", "every side must be greater than 0");
        }
        let (ol, ow, oh) = u.outer_mm;
        if ol < l || ow < w || oh < h {
            ctx.entry_error(KIND, id, "outer_mm", "smaller than the inside");
        }
        if u.footprint_mm.0 < ol.min(l) || u.footprint_mm.1 < ow.min(w) || u.footprint_mm.0 == 0 {
            ctx.entry_error(KIND, id, "footprint_mm", "smaller than the inside");
        }
        if u.empty_g == 0 {
            ctx.entry_error(KIND, id, "empty_g", "a container weighs something");
        }
        if u.holds.is_empty() {
            ctx.entry_error(KIND, id, "holds", "a container holds something");
        }
        if u.holds_letters() != (u.letters > 0) {
            ctx.entry_error(KIND, id, "letters", "set exactly when the container holds letters");
        }
        for h in &u.holds {
            if let Hold::Unit(k) = h
                && (!units.contains_key(k) || k == &u.id)
            {
                ctx.entry_error(KIND, id, "holds", format!("unknown or own container kind {k}"));
            }
        }
        if c.parcel_tiers.keys().any(|t| t.as_str() == id) {
            ctx.entry_error(KIND, id, "id", "a container is never a parcel tier");
        }
    }
    let s = &units.sorting;
    if s.cell_mm == 0 {
        ctx.file_error(SORTING_FILE, "cell_mm", "must be greater than 0");
    }
    for (field, v) in [
        ("missort_permille_overload", s.missort_permille_overload),
        ("missort_base_permille", s.missort_base_permille),
    ] {
        if v > 1000 {
            ctx.file_error(SORTING_FILE, field, "a permille is at most 1000");
        }
    }
    for (field, v) in [
        ("belt_items_per_cell", s.belt_items_per_cell),
        ("chute_items", s.chute_items),
        ("part_seconds", s.part_seconds),
    ] {
        if v == 0 {
            ctx.file_error(SORTING_FILE, field, "must be greater than 0");
        }
    }
}
