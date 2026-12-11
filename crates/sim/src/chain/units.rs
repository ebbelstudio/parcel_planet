//! Track E (Spur E), section S4: containers: letter crates, roll cages,
//! containers (`content/units/`).
//!
//! Owned by track E. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! A container is a bundle of shipments of a firm, never goods of a
//! customer: it has no sender, no recipient, no postage and never appears
//! in `parcel.list`. It has a kind, a state (open, closed, loaded, empty),
//! a destination, a place and a content. Room is counted in cells of
//! `cell_mm` (`balance/sorting.ron`): a parcel tier or a container takes its
//! outside rounded up to whole cells, a container offers its inside rounded
//! down. Letters take no cell; they count against `letters` of a letter
//! crate. This is counting, not packing: how boxes lie is not modelled.
//!
//! Nesting (data `holds`): letters only in letter crates; letter crates and
//! parcels in roll cages; parcels and roll cages in containers.
//!
//! Containers come with what is built (open question 40): every roll cage
//! spot and container spot brings one container. They never appear or
//! vanish otherwise; empty ones travel back on return trips
//! ([`plan_return`]).

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use content::chain::units::UnitKind;
use protocol::chain::{ChuteTarget, Place, UnitInfoView, UnitStatus};
use protocol::ids::{ParcelTierId, UnitKindId};
use protocol::{EventId, FirmId, ParcelId, SiteId, Tick, UnitId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Save format of this track's state. Raise it by one whenever
/// `UnitsState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// All containers of all firms. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitsState {
    /// Next free id.
    pub next: u64,
    pub units: BTreeMap<UnitId, Unit>,
    /// Sites and kinds below the shortage threshold (one message per drop).
    pub short: BTreeSet<(SiteId, UnitKindId)>,
}

/// One container.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub kind: UnitKindId,
    pub firm: FirmId,
    /// Site whose stock it belongs to while it is not loaded.
    pub site: SiteId,
    pub state: UnitStatus,
    pub target: Option<ChuteTarget>,
    pub at: Place,
    /// Shipments directly inside, in the order they were put in.
    pub parcels: Vec<ParcelId>,
    /// Containers directly inside.
    pub units: Vec<UnitId>,
    /// Cells taken by parcels and containers inside.
    pub cells_used: u32,
    /// Letters inside (letter crates).
    pub letters: u32,
    /// Shipments of a district put in the order of the tour (fine sorting).
    pub sequenced: bool,
}

/// Why a container did not take something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PutError {
    /// The kind does not hold this (letter loose in a roll cage, container
    /// in a roll cage, roll cage in a letter crate).
    NotAllowed,
    /// No room left.
    Full,
    /// Closed or loaded: nothing goes in or out.
    Shut,
}

/// What goes into a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// A parcel taking `cells`.
    Parcel { id: ParcelId, cells: u32 },
    /// A letter.
    Letter { id: ParcelId },
}

impl Piece {
    pub fn id(self) -> ParcelId {
        match self {
            Piece::Parcel { id, .. } | Piece::Letter { id } => id,
        }
    }
}

/// Cells taken by a box of `size_mm`, each side rounded up. Flat things
/// (one side 0, letters) take none.
pub fn cells_taken(size_mm: (u32, u32, u32), cell_mm: u32) -> u32 {
    let (a, b, c) = size_mm;
    if a == 0 || b == 0 || c == 0 {
        return 0;
    }
    a.div_ceil(cell_mm) * b.div_ceil(cell_mm) * c.div_ceil(cell_mm)
}

/// Cells a container offers inside, each side rounded down.
pub fn cells_inside(kind: &UnitKind, cell_mm: u32) -> u32 {
    let (a, b, c) = kind.inner_mm;
    (a / cell_mm) * (b / cell_mm) * (c / cell_mm)
}

/// Cells a container takes inside another one or in a cargo space.
pub fn cells_outside(kind: &UnitKind, cell_mm: u32) -> u32 {
    cells_taken(kind.outer_mm, cell_mm)
}

/// Cells of a parcel tier, from `content/parcels/tiers/`.
pub fn tier_cells(content: &content::ContentSet, tier: &ParcelTierId) -> u32 {
    let cell = content.chain.units.sorting.cell_mm;
    content.parcel_tiers.get(tier).map_or(0, |t| {
        cells_taken((t.size_mm.w, t.size_mm.h, t.size_mm.d), cell)
    })
}

impl Unit {
    /// A new empty container standing at `site`.
    pub fn new(id: UnitId, kind: UnitKindId, firm: FirmId, site: SiteId) -> Self {
        Unit {
            id,
            kind,
            firm,
            site,
            state: UnitStatus::Empty,
            target: None,
            at: Place::Store(site),
            parcels: Vec::new(),
            units: Vec::new(),
            cells_used: 0,
            letters: 0,
            sequenced: false,
        }
    }

    fn can_take(&self) -> Result<(), PutError> {
        match self.state {
            UnitStatus::Open | UnitStatus::Empty => Ok(()),
            UnitStatus::Closed | UnitStatus::Loaded => Err(PutError::Shut),
        }
    }

    /// Whether `piece` would fit now; changes nothing.
    pub fn fits(&self, kind: &UnitKind, cell_mm: u32, piece: Piece) -> Result<(), PutError> {
        self.can_take()?;
        match piece {
            Piece::Letter { .. } => {
                if !kind.holds_letters() {
                    return Err(PutError::NotAllowed);
                }
                if self.letters >= kind.letters {
                    return Err(PutError::Full);
                }
            }
            Piece::Parcel { cells, .. } => {
                if !kind.holds_parcels() {
                    return Err(PutError::NotAllowed);
                }
                if self.cells_used + cells > cells_inside(kind, cell_mm) {
                    return Err(PutError::Full);
                }
            }
        }
        Ok(())
    }

    /// Put a shipment in. On error nothing changes.
    pub fn put(&mut self, kind: &UnitKind, cell_mm: u32, piece: Piece) -> Result<(), PutError> {
        self.fits(kind, cell_mm, piece)?;
        match piece {
            Piece::Letter { id } => {
                self.letters += 1;
                self.parcels.push(id);
            }
            Piece::Parcel { id, cells } => {
                self.cells_used += cells;
                self.parcels.push(id);
            }
        }
        if self.state == UnitStatus::Empty {
            self.state = UnitStatus::Open;
        }
        Ok(())
    }

    /// Put another container in. On error nothing changes.
    pub fn put_unit(
        &mut self,
        kind: &UnitKind,
        cell_mm: u32,
        inner: &Unit,
        inner_kind: &UnitKind,
    ) -> Result<(), PutError> {
        self.can_take()?;
        if !kind.holds_unit(&inner.kind) || inner.id == self.id {
            return Err(PutError::NotAllowed);
        }
        let cells = cells_outside(inner_kind, cell_mm);
        if self.cells_used + cells > cells_inside(kind, cell_mm) {
            return Err(PutError::Full);
        }
        self.cells_used += cells;
        self.units.push(inner.id);
        if self.state == UnitStatus::Empty {
            self.state = UnitStatus::Open;
        }
        Ok(())
    }

    /// Take everything out; the container is empty again.
    pub fn empty_out(&mut self) -> (Vec<ParcelId>, Vec<UnitId>) {
        self.cells_used = 0;
        self.letters = 0;
        self.state = UnitStatus::Empty;
        self.target = None;
        self.sequenced = false;
        (
            std::mem::take(&mut self.parcels),
            std::mem::take(&mut self.units),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.parcels.is_empty() && self.units.is_empty()
    }
}

impl UnitsState {
    /// A new empty container at `site` (only when something is built:
    /// open question 40).
    pub fn create(&mut self, kind: UnitKindId, firm: FirmId, site: SiteId) -> UnitId {
        self.next += 1;
        let id = UnitId(self.next);
        self.units.insert(id, Unit::new(id, kind, firm, site));
        id
    }

    /// Empty containers of `kind` standing at `site`, lowest id first.
    pub fn empties_at<'a>(
        &'a self,
        site: SiteId,
        kind: &'a UnitKindId,
    ) -> impl Iterator<Item = UnitId> + 'a {
        self.units.values().filter_map(move |u| {
            (u.state == UnitStatus::Empty
                && u.at == Place::Store(site)
                && &u.kind == kind)
                .then_some(u.id)
        })
    }

    /// Note the stock of empty `kind` at `site`. True exactly when it just
    /// fell below `threshold` (one message per drop, open question E-63);
    /// it can fire again once the stock was back at the threshold.
    pub fn note_stock(&mut self, site: SiteId, kind: &UnitKindId, threshold: u32) -> bool {
        let stock = self.empties_at(site, kind).count() as u32;
        let key = (site, kind.clone());
        if stock < threshold {
            self.short.insert(key)
        } else {
            self.short.remove(&key);
            false
        }
    }
}

/// Empty containers to take along on a trip (Keith, 10.12.2026: the
/// dispatcher plans returns by itself). `from_empty` are the empty
/// containers at the start, lowest id first; the start keeps `from_need`,
/// the destination lacks `to_need - to_stock`, and the vehicle has room
/// for `free` of them.
pub fn plan_return(
    from_empty: &[UnitId],
    from_need: u32,
    to_stock: u32,
    to_need: u32,
    free: u32,
) -> Vec<UnitId> {
    let surplus = (from_empty.len() as u32).saturating_sub(from_need);
    let lack = to_need.saturating_sub(to_stock);
    let n = surplus.min(lack).min(free) as usize;
    from_empty[..n].to_vec()
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track: no container over its room, no shipment or
/// container in two containers.
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let units = &g.state.chain.units;
    let data = &g.content.chain.units;
    let cell = data.sorting.cell_mm;
    let mut seen_parcels = BTreeSet::new();
    let mut seen_units = BTreeSet::new();
    for u in units.units.values() {
        if let Some(kind) = data.get(&u.kind)
            && (u.cells_used > cells_inside(kind, cell) || u.letters > kind.letters)
        {
            g.violation(
                out,
                "E-SIM-0014",
                "capacity.respected",
                format!(
                    "container {} holds {} cells and {} letters, room {} cells and {} letters",
                    u.id.0,
                    u.cells_used,
                    u.letters,
                    cells_inside(kind, cell),
                    kind.letters
                ),
            );
        }
        for p in &u.parcels {
            if !seen_parcels.insert(*p) {
                g.violation(
                    out,
                    "E-SIM-0012",
                    "parcel.one_place",
                    format!("shipment {} is in two containers", p.0),
                );
            }
        }
        for inner in &u.units {
            if !seen_units.insert(*inner) {
                g.violation(
                    out,
                    "E-SIM-0012",
                    "parcel.one_place",
                    format!("container {} is in two containers", inner.0),
                );
            }
        }
    }
}

/// `query.unit.info`.
pub(crate) fn query_unit_info(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let id = UnitId(crate::query::arg_u64(args, "unit")?);
    let Some(u) = g.state.chain.units.units.get(&id) else {
        let view = UnitInfoView { implemented: true, ..UnitInfoView::default() };
        return Ok(serde_json::to_value(view).expect("views serialize"));
    };
    let data = &g.content.chain.units;
    let cells_total = data.get(&u.kind).map_or(0, |k| cells_inside(k, data.sorting.cell_mm));
    let view = UnitInfoView {
        implemented: true,
        unit: Some(u.id),
        firm: Some(u.firm),
        kind: Some(u.kind.clone()),
        state: Some(u.state),
        target: u.target,
        at: Some(u.at),
        parcels: u.parcels.clone(),
        cells_used: u.cells_used,
        cells_total,
        letters: u.letters,
        units: u.units.clone(),
        sequenced: u.sequenced,
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

// Events of this track: `unit.closed`, `unit.loaded`, `unit.unloaded`.

#[cfg(test)]
mod tests {
    use super::*;
    use content::chain::units::Hold;

    const CELL: u32 = 125;

    fn kind(id: &str, inner: (u32, u32, u32), outer: (u32, u32, u32), holds: Vec<Hold>, letters: u32) -> UnitKind {
        UnitKind {
            id: UnitKindId(id.into()),
            name_key: String::new(),
            desc_key: None,
            inner_mm: inner,
            outer_mm: outer,
            empty_g: 1,
            footprint_mm: (outer.0, outer.1),
            holds,
            letters,
        }
    }

    fn crate_() -> UnitKind {
        kind("letter_crate", (480, 230, 230), (500, 250, 250), vec![Hold::Letters], 3)
    }
    fn cage() -> UnitKind {
        kind(
            "roll_cage",
            (1000, 1000, 1500),
            (1000, 1000, 1750),
            vec![Hold::Parcels, Hold::Unit(UnitKindId("letter_crate".into()))],
            0,
        )
    }
    fn container() -> UnitKind {
        kind(
            "container_20",
            (5900, 2350, 2375),
            (6058, 2438, 2591),
            vec![Hold::Parcels, Hold::Unit(UnitKindId("roll_cage".into()))],
            0,
        )
    }
    fn unit(id: u64, k: &UnitKind) -> Unit {
        Unit::new(UnitId(id), k.id.clone(), FirmId(1), SiteId(1))
    }
    const M: u32 = 16; // 500 × 250 × 250 mm

    /// E-02: a letter crate takes the room of a parcel M.
    #[test]
    fn e02_letter_crate_takes_the_room_of_a_parcel_m() {
        assert_eq!(cells_taken((500, 250, 250), CELL), M);
        assert_eq!(cells_outside(&crate_(), CELL), M);
        let mut a = unit(1, &cage());
        let mut b = unit(2, &cage());
        a.put_unit(&cage(), CELL, &unit(3, &crate_()), &crate_()).unwrap();
        b.put(&cage(), CELL, Piece::Parcel { id: ParcelId(9), cells: M }).unwrap();
        assert_eq!(a.cells_used, b.cells_used);
        assert_eq!(cage().footprint_mm, (1000, 1000));
    }

    /// E-04: room in cells; full means the next parcel is refused.
    #[test]
    fn e04_room_is_counted_in_cells() {
        let k = cage();
        let room = cells_inside(&k, CELL);
        assert_eq!(room, 8 * 8 * 12);
        let mut u = unit(1, &k);
        let mut n = 0;
        while u.put(&k, CELL, Piece::Parcel { id: ParcelId(n), cells: M }).is_ok() {
            n += 1;
        }
        assert_eq!(n as u32, room / M);
        assert_eq!(u.put(&k, CELL, Piece::Parcel { id: ParcelId(999), cells: M }), Err(PutError::Full));
        assert_eq!(u.parcels.len() as u64, n);
        // mixed tiers: never above the room, XL last does not fit
        let mut u = unit(2, &k);
        let mix = [2, 4, 8, 16, 32, 64];
        let mut i = 0u64;
        loop {
            let c = mix[(i % 6) as usize];
            if u.put(&k, CELL, Piece::Parcel { id: ParcelId(i), cells: c }).is_err() {
                break;
            }
            i += 1;
        }
        assert!(u.cells_used <= room);
        assert_eq!(u.cells_used, u.parcels.len() as u32 / 6 * 126 + mix.iter().take(u.parcels.len() % 6).sum::<u32>());
        assert_eq!(u.put(&k, CELL, Piece::Parcel { id: ParcelId(7777), cells: 64 }), Err(PutError::Full));
    }

    /// E-05: nesting rules; a refused put changes nothing.
    #[test]
    fn e05_nesting_rules() {
        let (lc, rc, ct) = (crate_(), cage(), container());
        let mut c = unit(1, &rc);
        let before = c.clone();
        assert_eq!(c.put(&rc, CELL, Piece::Letter { id: ParcelId(1) }), Err(PutError::NotAllowed));
        assert_eq!(c.put_unit(&rc, CELL, &unit(2, &ct), &ct), Err(PutError::NotAllowed));
        assert_eq!(c, before);
        let mut l = unit(3, &lc);
        assert_eq!(l.put_unit(&lc, CELL, &unit(4, &rc), &rc), Err(PutError::NotAllowed));
        assert_eq!(l.put(&lc, CELL, Piece::Parcel { id: ParcelId(5), cells: 2 }), Err(PutError::NotAllowed));
        l.put(&lc, CELL, Piece::Letter { id: ParcelId(6) }).unwrap();
        c.put_unit(&rc, CELL, &l, &lc).unwrap();
        let mut box_ = unit(5, &ct);
        box_.put_unit(&ct, CELL, &c, &rc).unwrap();
        box_.put(&ct, CELL, Piece::Parcel { id: ParcelId(7), cells: M }).unwrap();
        assert_eq!(l.letters, 1);
        // letters count against `letters`
        l.put(&lc, CELL, Piece::Letter { id: ParcelId(8) }).unwrap();
        l.put(&lc, CELL, Piece::Letter { id: ParcelId(9) }).unwrap();
        assert_eq!(l.put(&lc, CELL, Piece::Letter { id: ParcelId(10) }), Err(PutError::Full));
        // closed takes nothing
        l.state = UnitStatus::Closed;
        assert_eq!(l.put(&lc, CELL, Piece::Letter { id: ParcelId(11) }), Err(PutError::Shut));
    }

    /// E-61: return trips take what the destination lacks, never more than
    /// the room, and leave the start its own need.
    #[test]
    fn e61_return_plan() {
        let e: Vec<UnitId> = (1..=10).map(UnitId).collect();
        // surplus 6, lack 4, room 8 -> 4
        assert_eq!(plan_return(&e, 4, 1, 5, 8), e[..4].to_vec());
        // no lack
        assert!(plan_return(&e, 4, 5, 5, 8).is_empty());
        // no room
        assert!(plan_return(&e, 4, 0, 5, 0).is_empty());
        // own need: start has 3, needs 3
        assert!(plan_return(&e[..3], 3, 0, 5, 8).is_empty());
        // room limits
        assert_eq!(plan_return(&e, 0, 0, 9, 2).len(), 2);
    }

    /// E-63: one message per drop below the threshold.
    #[test]
    fn e63_shortage_fires_once_per_drop() {
        let mut s = UnitsState::default();
        let k = UnitKindId("roll_cage".into());
        let ids: Vec<UnitId> = (0..3).map(|_| s.create(k.clone(), FirmId(1), SiteId(1))).collect();
        assert!(!s.note_stock(SiteId(1), &k, 2));
        s.units.get_mut(&ids[0]).unwrap().state = UnitStatus::Open;
        s.units.get_mut(&ids[1]).unwrap().state = UnitStatus::Open;
        assert!(s.note_stock(SiteId(1), &k, 2));
        assert!(!s.note_stock(SiteId(1), &k, 2));
        s.units.get_mut(&ids[0]).unwrap().state = UnitStatus::Empty;
        assert!(!s.note_stock(SiteId(1), &k, 2));
        s.units.get_mut(&ids[0]).unwrap().state = UnitStatus::Open;
        assert!(s.note_stock(SiteId(1), &k, 2));
    }
}
