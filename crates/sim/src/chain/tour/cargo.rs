//! The cargo space of a tour vehicle: shipments packed into a grid of
//! 125 mm cells (`engine/packing`). Letters travel in letter crates; a crate
//! takes the place of a parcel of tier `letter_crate_tier`. What does not
//! fit stays in the store and is listed as left behind (C-12 to C-16).

use content::chain::delivery::DeliveryBalance;
use content::{ContentSet, ParcelTier, ShipmentKind, Vehicle};
use packing::{Dims, Placed, Space};
use protocol::ParcelId;
use protocol::ids::ParcelTierId;
use serde::{Deserialize, Serialize};

/// Edge of the fine grid all tier sizes sit on.
pub const CELL_MM: u32 = 125;

/// Cells of a parcel tier; letters are flat and have none.
pub fn tier_dims(tier: &ParcelTier) -> Dims {
    if tier.kind == ShipmentKind::Letter {
        return Dims::new(0, 0, 0);
    }
    let c = |mm: u32| u8::try_from(mm.div_ceil(CELL_MM)).unwrap_or(u8::MAX);
    Dims::new(c(tier.size_mm.w), c(tier.size_mm.d), c(tier.size_mm.h))
}

/// The cargo space of a vehicle model in fine cells.
pub fn space_dims(model: &Vehicle) -> Dims {
    let g = &model.interior_grid;
    let per = g.cell_mm / CELL_MM;
    let c = |n: u32| u8::try_from(n * per).unwrap_or(u8::MAX);
    Dims::new(c(u32::from(g.w)), c(u32::from(g.h)), c(u32::from(g.levels)))
}

/// One shipment to load, in loading order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub parcel: ParcelId,
    pub tier: ParcelTierId,
}

/// Where a loaded parcel lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub parcel: ParcelId,
    pub at: Placed,
}

/// Result of loading: parcels with their place, letter crates with their
/// place and letters, and what stayed behind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
    pub parcels: Vec<Slot>,
    pub crates: Vec<(Placed, Vec<ParcelId>)>,
    pub left_behind: Vec<ParcelId>,
}

impl Load {
    /// Every shipment that went into the vehicle.
    pub fn loaded(&self) -> impl Iterator<Item = ParcelId> + '_ {
        self.parcels
            .iter()
            .map(|s| s.parcel)
            .chain(self.crates.iter().flat_map(|(_, l)| l.iter().copied()))
    }

    pub fn loaded_count(&self) -> usize {
        self.parcels.len() + self.crates.iter().map(|(_, l)| l.len()).sum::<usize>()
    }
}

/// Load `items` in their order into an empty space. Letters go first into
/// as many crates as they need (`letters_per_crate`), then the parcels.
/// An unknown tier counts as not fitting.
pub fn load(content: &ContentSet, dims: Dims, items: &[Item]) -> Load {
    let d: &DeliveryBalance = &content.chain.delivery;
    let mut space = Space::new(dims);
    let mut out = Load::default();
    let is_letter = |t: &ParcelTierId| {
        content
            .parcel_tiers
            .get(t)
            .is_some_and(|t| t.kind == ShipmentKind::Letter)
    };
    let crate_dims = content
        .parcel_tiers
        .get(&d.letter_crate_tier)
        .map(tier_dims)
        .unwrap_or(Dims::new(0, 0, 0));
    let per_crate = d.letters_per_crate.max(1) as usize;
    let letters: Vec<ParcelId> = items.iter().filter(|i| is_letter(&i.tier)).map(|i| i.parcel).collect();
    for chunk in letters.chunks(per_crate) {
        match space.place(crate_dims) {
            Some(at) => out.crates.push((at, chunk.to_vec())),
            None => out.left_behind.extend_from_slice(chunk),
        }
    }
    for item in items.iter().filter(|i| !is_letter(&i.tier)) {
        let placed = content
            .parcel_tiers
            .get(&item.tier)
            .and_then(|t| space.place(tier_dims(t)));
        match placed {
            Some(at) => out.parcels.push(Slot { parcel: item.parcel, at }),
            None => out.left_behind.push(item.parcel),
        }
    }
    out
}

/// Whether a load is sound: every place inside the space, no two overlap
/// (self-check E-SIM-0100, C-15).
pub fn is_sound(dims: Dims, load: &Load) -> bool {
    let mut space = Space::new(dims);
    load.parcels
        .iter()
        .map(|s| s.at)
        .chain(load.crates.iter().map(|(p, _)| *p))
        .all(|p| space.put(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn content() -> Arc<ContentSet> {
        crate::chain::tour::test_content()
    }

    fn tier(s: &str) -> ParcelTierId {
        ParcelTierId::new(s).unwrap()
    }

    fn items(list: &[&str]) -> Vec<Item> {
        list.iter()
            .enumerate()
            .map(|(i, t)| Item { parcel: ParcelId(i as u64), tier: tier(t) })
            .collect()
    }

    fn van(c: &ContentSet) -> Dims {
        space_dims(c.vehicles.values().find(|v| v.id.as_str() == "postvan_a").expect("postvan_a"))
    }

    /// C-12: three fixed lists bigger than the van; nothing overlaps or
    /// sticks out, the used cells never exceed the space.
    #[test]
    fn overfull_lists_stay_inside_the_space() {
        let c = content();
        let dims = van(&c);
        assert_eq!(dims, Dims::new(24, 12, 4));
        for list in [
            vec!["xl"; 30],
            ["xs", "s", "m", "l", "xl"].repeat(15),
            ["m", "letter", "l"].repeat(40),
        ] {
            let l = load(&c, dims, &items(&list));
            assert!(!l.left_behind.is_empty(), "list is bigger than the van");
            assert!(is_sound(dims, &l));
            // C-13: loaded + left behind = all
            assert_eq!(l.loaded_count() + l.left_behind.len(), list.len());
        }
    }

    /// C-14: a list that fills the van exactly; one more XS stays behind.
    #[test]
    fn exactly_full_then_one_more_stays() {
        let c = content();
        let dims = van(&c);
        let xl = (dims.volume() / 64) as usize;
        let l = load(&c, dims, &items(&vec!["xl"; xl]));
        assert!(l.left_behind.is_empty());
        let mut list = vec!["xl"; xl];
        list.push("xs");
        let l = load(&c, dims, &items(&list));
        assert_eq!(l.left_behind, vec![ParcelId(xl as u64)]);
    }

    /// C-16: 20 letters need one crate with the place of an M parcel.
    #[test]
    fn letters_take_crates() {
        let c = content();
        let dims = van(&c);
        let l = load(&c, dims, &items(&vec!["letter"; 20]));
        assert_eq!(l.crates.len(), 1);
        assert!(l.parcels.is_empty());
        let m = tier_dims(&c.parcel_tiers[&tier("m")]);
        assert_eq!(l.crates[0].0.size.volume(), m.volume());
        let per = c.chain.delivery.letters_per_crate as usize;
        let l = load(&c, dims, &items(&vec!["letter"; per + 1]));
        assert_eq!(l.crates.len(), 2);
    }

    #[test]
    fn a_broken_load_is_found() {
        let c = content();
        let dims = van(&c);
        let mut l = load(&c, dims, &items(&["m", "m"]));
        assert!(is_sound(dims, &l));
        l.parcels[1].at = l.parcels[0].at;
        assert!(!is_sound(dims, &l));
    }
}
