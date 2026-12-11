//! Track E (Spur E), section S4: sorting plan, scanner failures, manual
//! check, chutes, letter line (uses `engine/flow`).
//!
//! Owned by track E. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! A site with the role sorting has a [`Plant`]: its parts as segments of a
//! `flow::Network`, one network step per game tick. The network computes
//! every time (queues, throughput, staff share, back pressure); this file
//! only builds the network from the parts, decides the exits (scanner
//! result, chute of the destination, wrong chute under overload) and turns
//! the moves into events. A plant nobody looks at computes the same, and a
//! plant without work costs nothing per tick (`Plant::idle`).
//!
//! Parcel line: gates (telescopic unloaders) → belt → scanner → diverter →
//! chute sorter → chutes; unread parcels go from the diverter to the manual
//! check, which puts a new printed label on (open question 37) and hands
//! them to the chute sorter. Letter line: letter line → letter sorter (reads
//! like a scanner, open question 41) → compartments; unread letters go to
//! the manual letter sort. A destination without chute waits in front of the
//! chute sorter (`Stage::Hold`) until the plan gives it one.
//!
//! Interface for the other tracks (signatures in this file):
//!
//! - [`install`]: a site gets its plant from its parts (K when built, test
//!   kits directly).
//! - [`arrive`]: a vehicle reached the site with loose shipments and
//!   containers (C, G, H report the arrival).
//! - [`set_destinations`]: next destinations of the site from the routing
//!   table; the dispatcher plans the chutes (G).
//! - [`set_departures`]: next cut-offs per destination (G).
//! - [`load`]: a vehicle at the gate takes the closed containers of its
//!   destination (C, G, H).
//! - [`set_staff`]: staff present per part (B).
//!
//! Open in the contract (asked of track 0): the events `unit.opened` and
//! `unit.shortage`, the rejection codes `sortplan.set.unknown_target` and
//! `sortplan.set.no_sorting_role`, and the fields `set_by`, compartments,
//! `cells_used`, `cells_total`, `carrier`, `sequenced` of the views.

use super::units::{self, Piece, PutError, Unit};
use super::{Cx, Out};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use content::ContentSet;
use content::types::{GridPart, GridRole};
use flow::{ItemId, Move, Network, SegmentId, SegmentParams};
use protocol::chain::{
    ChuteAssignment, ChuteRow, ChuteTarget, CompartmentRow, Conveyance, Dock, Label, Place, SetBy,
    SortplanView, UnitStatus,
};
use protocol::ids::{GridPartId, UnitKindId};
use protocol::{
    Cause, ChuteId, Event, EventId, FirmId, ParcelId, PartNo, Reject, RejectCode, SiteId, Tick,
    UnitId, VehicleId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

/// Save format of this track's state. Raise it by one whenever
/// `SortingState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// Salt of the scanner roll; the roll is over shipment and part (open
/// question 42).
const SALT_READ: u64 = 0x5C4A_0001;
/// Salt of the wrong-chute roll.
const SALT_MISSORT: u64 = 0x5C4A_0002;

/// Kinds of containers the plant uses (ids of `content/units/`).
const ROLL_CAGE: &str = "roll_cage";
const LETTER_CRATE: &str = "letter_crate";
const CONTAINER: &str = "container_20";

/// Places of a queue that holds whatever comes: reject belts in front of
/// manual checks and the wait in front of the chute sorter. Shipments
/// there never block the line behind them.
const QUEUE: u32 = u32::MAX / 2;

/// State of track E. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortingState {
    pub plants: BTreeMap<SiteId, Plant>,
}

/// Which line a part belongs to (the builder knows from the placement).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Line {
    Parcels,
    Letters,
}

/// A part the plant is built from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlantPart {
    pub no: PartNo,
    pub part: GridPartId,
    pub line: Line,
}

/// What happens at a segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Unload { gate: u16 },
    Belt,
    Scanner,
    Diverter,
    Check,
    Sorter,
    /// A chute, numbered from 1.
    Chute(u16),
    /// In front of the chute sorter: no chute for the destination yet.
    Hold,
    /// End of the reject belt when no manual check is built.
    Reject,
    LetterLine,
    LetterSorter,
    LetterCheck,
    /// A compartment of the letter sorter, numbered from 1.
    Compartment(u16),
    LetterHold,
    LetterReject,
}

/// A segment of the network and the part it stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seg {
    pub stage: Stage,
    pub part: PartNo,
}

/// A shipment arriving at the plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Incoming {
    pub parcel: ParcelId,
    pub label: Label,
    /// Cells of its tier (0 for letters).
    pub cells: u32,
    pub letter: bool,
    /// Next destination from the route.
    pub target: ChuteTarget,
}

/// A shipment on the plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub label: Label,
    pub cells: u32,
    pub letter: bool,
    pub target: ChuteTarget,
    /// The manual check put a printed label on (open question 37).
    pub relabelled: bool,
}

impl Item {
    fn label_now(&self) -> Label {
        if self.relabelled { Label::Printed } else { self.label }
    }
}

/// A gate with its unloader.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
    pub part: PartNo,
    pub seg: u32,
    pub vehicle: Option<VehicleId>,
    /// Loose shipments still in the vehicle, in unloading order.
    pub queue: VecDeque<ParcelId>,
    /// Containers taken off the vehicle and not yet emptied.
    pub units: VecDeque<UnitId>,
}

/// A chute or compartment with its destination.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chute {
    pub target: Option<ChuteTarget>,
    /// Set by the player (`sortplan.set`); the dispatcher keeps it.
    pub by_player: bool,
    /// Open container under it.
    pub unit: Option<UnitId>,
}

/// Next cut-off for a destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Departure {
    pub target: ChuteTarget,
    pub cutoff: Tick,
}

/// A vehicle waiting in the yard for a free gate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub vehicle: VehicleId,
    pub loose: Vec<ParcelId>,
    pub units: Vec<UnitId>,
}

/// The sorting plant of one site.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plant {
    pub site: SiteId,
    pub firm: FirmId,
    /// Tick of network step 0.
    pub base: Tick,
    pub segs: Vec<Seg>,
    pub gates: Vec<Gate>,
    pub yard: VecDeque<Waiting>,
    /// Letters of emptied crates waiting at the letter line.
    pub letters: VecDeque<ParcelId>,
    /// Letter crates waiting to be emptied at the letter line.
    pub crates: VecDeque<UnitId>,
    pub chutes: Vec<Chute>,
    pub compartments: Vec<Chute>,
    /// Closed containers standing at the gate for their departure.
    pub staged: Vec<UnitId>,
    pub departures: Vec<Departure>,
    pub items: BTreeMap<ParcelId, Item>,
    /// Grid part of each part number.
    pub parts: BTreeMap<PartNo, GridPartId>,
    /// The plan changed: waiting shipments look for their chute again.
    pub replan: bool,
    pub net: Network,
}

impl PartialEq for Plant {
    fn eq(&self, o: &Self) -> bool {
        self.site == o.site
            && self.firm == o.firm
            && self.base == o.base
            && self.segs == o.segs
            && self.gates == o.gates
            && self.yard == o.yard
            && self.letters == o.letters
            && self.crates == o.crates
            && self.chutes == o.chutes
            && self.compartments == o.compartments
            && self.staged == o.staged
            && self.departures == o.departures
            && self.items == o.items
            && self.parts == o.parts
            && self.replan == o.replan
            && self.net.hash() == o.net.hash()
    }
}
impl Eq for Plant {}

/// Whether a shipment with `label` is read by a scanner failing
/// `fail_permille` of such labels. Pure: the roll is over shipment, part
/// and game seed only, so two runs read the same shipments and every
/// scanner rolls anew (open question 42).
pub fn reads(seed: u64, parcel: ParcelId, part: PartNo, fail_permille: u32) -> bool {
    det::roll_below(seed, parcel.0, u64::from(part.0), SALT_READ, 1000) >= u64::from(fail_permille)
}

/// Whether a shipment goes to a wrong chute, given the share in permille.
pub fn missorts(seed: u64, parcel: ParcelId, part: PartNo, permille: u32) -> bool {
    det::roll_below(seed, parcel.0, u64::from(part.0), SALT_MISSORT, 1000) < u64::from(permille)
}

/// Failure rate of a reader for a label.
fn fail_permille(part: &GridPart, label: Label) -> u32 {
    part.scanner.as_ref().map_or(0, |s| match label {
        Label::Printed => s.fail_printed_permille,
        Label::Handwritten => s.fail_handwritten_permille,
        Label::Damaged => s.fail_damaged_permille,
    })
}

/// The dispatcher's plan: chutes set by the player stay; every other
/// destination gets the next free chute in the order of `targets`
/// (sorted, so the same table gives the same plan). If chutes run short,
/// the last free one becomes "rest" (open question 38).
pub fn dispatch_plan(chutes: &mut [Chute], targets: &[ChuteTarget]) {
    let mut wanted: Vec<ChuteTarget> = targets.to_vec();
    wanted.sort();
    wanted.dedup();
    for c in chutes.iter_mut().filter(|c| !c.by_player) {
        c.target = None;
    }
    wanted.retain(|t| !chutes.iter().any(|c| c.target == Some(*t)));
    let free: Vec<usize> = (0..chutes.len()).filter(|&i| chutes[i].target.is_none()).collect();
    let rest_needed = wanted.len() > free.len()
        && !chutes.iter().any(|c| c.target == Some(ChuteTarget::Rest));
    let direct = if rest_needed { free.len().saturating_sub(1) } else { free.len() };
    for (slot, t) in free.iter().zip(wanted.iter()).take(direct) {
        chutes[*slot].target = Some(*t);
    }
    if rest_needed && let Some(&last) = free.last() {
        chutes[last].target = Some(ChuteTarget::Rest);
    }
}

/// Exit index for a destination among `chutes`: its own chute, else rest,
/// else none.
fn chute_for(chutes: &[Chute], target: ChuteTarget) -> Option<usize> {
    chutes
        .iter()
        .position(|c| c.target == Some(target))
        .or_else(|| chutes.iter().position(|c| c.target == Some(ChuteTarget::Rest)))
}

/// A wrong chute for a shipment whose own chute is `right`: the next chute
/// after it with another destination.
fn wrong_chute(chutes: &[Chute], right: usize) -> Option<usize> {
    let n = chutes.len();
    (1..n)
        .map(|k| (right + k) % n)
        .find(|&i| chutes[i].target.is_some() && chutes[i].target != chutes[right].target)
}

/// Why a plant was not built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlantError {
    UnknownPart(GridPartId),
    Flow(flow::FlowError),
}

impl Plant {
    /// Build the plant of `site` from its parts at `tick`.
    pub fn build(
        site: SiteId,
        firm: FirmId,
        tick: Tick,
        parts: &[PlantPart],
        content: &ContentSet,
        seconds_per_tick: u64,
    ) -> Result<Plant, PlantError> {
        let s = &content.chain.units.sorting;
        let ticks_per_hour = (3600 / seconds_per_tick.max(1)) as u32;
        let travel = u64::from(s.part_seconds).div_ceil(seconds_per_tick.max(1)).max(1) as u32;
        let mut segs: Vec<Seg> = Vec::new();
        let mut params: Vec<SegmentParams> = Vec::new();
        let grid = |p: &PlantPart| {
            content
                .grid_parts
                .get(&p.part)
                .ok_or_else(|| PlantError::UnknownPart(p.part.clone()))
        };
        let add = |stage: Stage, part: PartNo, gp: &GridPart, capacity: u32, segs: &mut Vec<Seg>, params: &mut Vec<SegmentParams>| {
            segs.push(Seg { stage, part });
            // a segment must hold what passes in one travel time, or its
            // capacity and not its throughput would limit it
            let flowing = (u64::from(gp.throughput_per_hour.max(1)) * u64::from(travel))
                .div_ceil(u64::from(ticks_per_hour.max(1))) as u32
                + 1;
            params.push(SegmentParams {
                capacity: capacity.max(flowing),
                travel_steps: travel,
                rate_num: gp.throughput_per_hour.max(1),
                rate_den: ticks_per_hour.max(1),
                staff_required: gp.staff,
            });
            (segs.len() - 1) as u32
        };
        let cap_of = |gp: &GridPart| gp.size_cells.0 * gp.size_cells.1 * s.belt_items_per_cell;
        let first = |line: Line, role: GridRole| -> Result<Option<(&PlantPart, &GridPart)>, PlantError> {
            for p in parts.iter().filter(|p| p.line == line) {
                let gp = grid(p)?;
                if gp.role == role {
                    return Ok(Some((p, gp)));
                }
            }
            Ok(None)
        };
        let mut edges: Vec<(u32, u32)> = Vec::new();
        let mut gates = Vec::new();
        let mut chutes = Vec::new();
        let mut compartments = Vec::new();

        // parcel line
        let belt = first(Line::Parcels, GridRole::Belt)?;
        let scanner = first(Line::Parcels, GridRole::Scanner)?;
        let diverter = first(Line::Parcels, GridRole::Diverter)?;
        let sorter = first(Line::Parcels, GridRole::ChuteSorter)?;
        let check = first(Line::Parcels, GridRole::ManualCheck)?;
        if let (Some(sc), Some(dv), Some(so)) = (scanner, diverter, sorter) {
            let mut belt_cap = 0;
            for p in parts.iter().filter(|p| p.line == Line::Parcels) {
                let gp = grid(p)?;
                if gp.role == GridRole::Belt {
                    belt_cap += cap_of(gp);
                }
            }
            let (belt_no, belt_gp) = belt.map_or((sc.0.no, sc.1), |(p, g)| (p.no, g));
            let b = add(Stage::Belt, belt_no, belt_gp, belt_cap.max(cap_of(belt_gp)), &mut segs, &mut params);
            for p in parts.iter().filter(|p| p.line == Line::Parcels) {
                let gp = grid(p)?;
                if gp.role == GridRole::Unload {
                    let gate = gates.len() as u16;
                    let u = add(Stage::Unload { gate }, p.no, gp, cap_of(gp), &mut segs, &mut params);
                    edges.push((u, b));
                    gates.push(Gate {
                        part: p.no,
                        seg: u,
                        vehicle: None,
                        queue: VecDeque::new(),
                        units: VecDeque::new(),
                    });
                }
            }
            let scn = add(Stage::Scanner, sc.0.no, sc.1, cap_of(sc.1), &mut segs, &mut params);
            let div = add(Stage::Diverter, dv.0.no, dv.1, cap_of(dv.1), &mut segs, &mut params);
            let sor = add(Stage::Sorter, so.0.no, so.1, cap_of(so.1), &mut segs, &mut params);
            edges.push((b, scn));
            edges.push((scn, div));
            edges.push((div, sor));
            if let Some((cp, cg)) = check {
                let chk = add(Stage::Check, cp.no, cg, QUEUE, &mut segs, &mut params);
                edges.push((div, chk));
                edges.push((chk, sor));
            } else {
                let rej = add(Stage::Reject, dv.0.no, dv.1, QUEUE, &mut segs, &mut params);
                edges.push((div, rej));
            }
            for n in 1..=so.1.chutes as u16 {
                let c = add(Stage::Chute(n), so.0.no, so.1, s.chute_items, &mut segs, &mut params);
                edges.push((sor, c));
                chutes.push(Chute::default());
            }
            let hold = add(Stage::Hold, so.0.no, so.1, QUEUE, &mut segs, &mut params);
            edges.push((sor, hold));
        }

        // letter line
        let line = first(Line::Letters, GridRole::LetterLine)?;
        let lsort = first(Line::Letters, GridRole::LetterSorter)?;
        let lcheck = first(Line::Letters, GridRole::ManualCheck)?;
        if let (Some(ll), Some(ls)) = (line, lsort) {
            let l = add(Stage::LetterLine, ll.0.no, ll.1, cap_of(ll.1), &mut segs, &mut params);
            let srt = add(Stage::LetterSorter, ls.0.no, ls.1, cap_of(ls.1), &mut segs, &mut params);
            edges.push((l, srt));
            let mut comps = Vec::new();
            for n in 1..=ls.1.chutes as u16 {
                let c = add(Stage::Compartment(n), ls.0.no, ls.1, s.chute_items, &mut segs, &mut params);
                edges.push((srt, c));
                comps.push(c);
                compartments.push(Chute::default());
            }
            let hold = add(Stage::LetterHold, ls.0.no, ls.1, QUEUE, &mut segs, &mut params);
            if let Some((cp, cg)) = lcheck {
                let chk = add(Stage::LetterCheck, cp.no, cg, QUEUE, &mut segs, &mut params);
                edges.push((srt, chk));
                for c in &comps {
                    edges.push((chk, *c));
                }
                edges.push((chk, hold));
            } else {
                let rej = add(Stage::LetterReject, ls.0.no, ls.1, QUEUE, &mut segs, &mut params);
                edges.push((srt, rej));
            }
            edges.push((srt, hold));
        }

        let mut net = Network::new();
        for (i, p) in params.iter().enumerate() {
            net.add_segment(SegmentId(i as u32), *p).map_err(PlantError::Flow)?;
        }
        for (a, b) in edges {
            net.connect(SegmentId(a), SegmentId(b)).map_err(PlantError::Flow)?;
        }
        Ok(Plant {
            site,
            firm,
            base: tick,
            segs,
            gates,
            yard: VecDeque::new(),
            letters: VecDeque::new(),
            crates: VecDeque::new(),
            chutes,
            compartments,
            staged: Vec::new(),
            departures: Vec::new(),
            items: BTreeMap::new(),
            parts: parts.iter().map(|p| (p.no, p.part.clone())).collect(),
            replan: false,
            net,
        })
    }

    fn seg_of(&self, stage: Stage) -> Option<u32> {
        self.segs.iter().position(|s| s.stage == stage).map(|i| i as u32)
    }

    /// Nothing to do: no shipment, vehicle or letter anywhere.
    pub fn idle(&self) -> bool {
        self.net.item_count() == 0
            && self.yard.is_empty()
            && self.letters.is_empty()
            && self.crates.is_empty()
            && self.gates.iter().all(|g| g.queue.is_empty() && g.units.is_empty())
    }

    /// Shipments waiting anywhere on the plant or at its gates.
    pub fn backlog(&self) -> u32 {
        self.items.len() as u32
    }

    /// Set the staff present at the segments of part `no`.
    pub fn set_staff(&mut self, no: PartNo, staff: u32) {
        for (i, s) in self.segs.iter().enumerate() {
            if s.part == no && !matches!(s.stage, Stage::Chute(_) | Stage::Compartment(_) | Stage::Hold | Stage::LetterHold | Stage::Reject | Stage::LetterReject) {
                let _ = self.net.set_staff(SegmentId(i as u32), staff);
            }
        }
    }

    /// Staff every part fully (data `staff` of each part).
    pub fn staff_fully(&mut self) {
        for i in 0..self.segs.len() {
            if let Ok(st) = self.net.stats(SegmentId(i as u32)) {
                let _ = self.net.set_staff(SegmentId(i as u32), st.staff_required);
            }
        }
    }

    /// The dispatcher plans chutes and compartments for `targets`.
    pub fn set_destinations(&mut self, targets: &[ChuteTarget]) {
        dispatch_plan(&mut self.chutes, targets);
        dispatch_plan(&mut self.compartments, targets);
        self.replan = true;
    }

    /// Where a shipment on segment `seg` is.
    fn place(&self, seg: u32) -> Place {
        Place::Part {
            site: self.site,
            part: self.segs[seg as usize].part,
            offset_dm: 0,
        }
    }

    /// Part of the first gate: closed containers stand there.
    fn gate_place(&self) -> Place {
        Place::Part {
            site: self.site,
            part: self.gates.first().map_or(PartNo(0), |g| g.part),
            offset_dm: 0,
        }
    }
}

/// Router of one step: reads labels, finds chutes, sends to wrong chutes
/// under overload.
struct Route<'a> {
    seed: u64,
    segs: &'a [Seg],
    items: &'a BTreeMap<ParcelId, Item>,
    chutes: &'a [Chute],
    compartments: &'a [Chute],
    content: &'a ContentSet,
    parts: &'a BTreeMap<PartNo, GridPartId>,
    /// Chute sorter has more than it can sort in this step.
    overload: bool,
    missort_overload: u32,
    missort_base: u32,
}

impl Route<'_> {
    /// Read result of the reader `part` (the scanner in front of the
    /// diverter, or the letter sorter itself).
    fn read(&self, part: PartNo, parcel: ParcelId) -> bool {
        let item = self.items.get(&parcel);
        let fail = self
            .parts
            .get(&part)
            .and_then(|id| self.content.grid_parts.get(id))
            .zip(item)
            .map_or(0, |(gp, it)| fail_permille(gp, it.label_now()));
        reads(self.seed, parcel, part, fail)
    }

    /// Index into `exits` of the chute for the shipment, or the hold
    /// (always the last exit after the chutes).
    fn chute_exit(&self, seg: SegmentId, parcel: ParcelId, list: &[Chute], exits: &[SegmentId], hold: SegmentId) -> SegmentId {
        let Some(item) = self.items.get(&parcel) else {
            return hold;
        };
        let Some(right) = chute_for(list, item.target) else {
            return hold;
        };
        let part = self.segs[seg.0 as usize].part;
        let share = self.missort_base + if self.overload { self.missort_overload } else { 0 };
        let i = if share > 0 && missorts(self.seed, parcel, part, share.min(1000)) {
            wrong_chute(list, right).unwrap_or(right)
        } else {
            right
        };
        exits[i]
    }
}

impl flow::Router for Route<'_> {
    fn route(&mut self, seg: SegmentId, item: ItemId, exits: &[SegmentId]) -> SegmentId {
        let parcel = ParcelId(item.0);
        let stage = self.segs[seg.0 as usize].stage;
        let stage_of = |s: &SegmentId| self.segs[s.0 as usize].stage;
        let find = |want: fn(Stage) -> bool| exits.iter().copied().find(|s| want(stage_of(s)));
        match stage {
            Stage::Diverter => {
                let scanner = self.segs.iter().find(|s| s.stage == Stage::Scanner).map_or(PartNo(0), |s| s.part);
                if self.read(scanner, parcel) {
                    find(|s| s == Stage::Sorter).unwrap_or(exits[0])
                } else {
                    find(|s| matches!(s, Stage::Check | Stage::Reject)).unwrap_or(exits[0])
                }
            }
            Stage::Sorter => {
                let hold = find(|s| s == Stage::Hold).unwrap_or(exits[0]);
                self.chute_exit(seg, parcel, self.chutes, exits, hold)
            }
            Stage::LetterSorter | Stage::LetterCheck => {
                let hold = find(|s| s == Stage::LetterHold).unwrap_or(exits[0]);
                if stage == Stage::LetterSorter && !self.read(self.segs[seg.0 as usize].part, parcel) {
                    return find(|s| matches!(s, Stage::LetterCheck | Stage::LetterReject)).unwrap_or(hold);
                }
                // no missorting of letters: the letter sorter has no diverter
                let Some(item) = self.items.get(&parcel) else { return hold };
                chute_for(self.compartments, item.target).map_or(hold, |i| exits[i])
            }
            _ => exits[0],
        }
    }
}

/// Rule cause of the plant.
fn rule(name: &str) -> Cause {
    Cause::Rule { rule: name.to_string() }
}

/// Every tick.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    if g.state.chain.sorting.plants.is_empty() {
        return;
    }
    let content = g.content.clone();
    let seed = g.state.settings.seed;
    let chain = &mut g.state.chain;
    for plant in chain.sorting.plants.values_mut() {
        if plant.idle() && plant.departures.iter().all(|d| d.cutoff > tick) {
            // nothing moves: the network has nothing to compute; keep it
            // in step with the clock so times stay exact
            continue;
        }
        step_plant(plant, &mut chain.units, &content, seed, tick, out);
    }
}

/// One tick of one plant.
pub fn step_plant(
    plant: &mut Plant,
    units_state: &mut units::UnitsState,
    content: &ContentSet,
    seed: u64,
    tick: Tick,
    out: &mut Out,
) {
    // the network counts steps from `base`; catch up on skipped idle ticks
    let due = tick.0.saturating_sub(plant.base.0);
    if plant.net.now() < due {
        let mut sink = Vec::new();
        let _ = plant.net.advance(due - plant.net.now(), &mut flow::FirstExit, &mut sink);
    }
    feed(plant, units_state, content, tick, out);
    let s = &content.chain.units.sorting;
    let overload = plant
        .seg_of(Stage::Sorter)
        .and_then(|i| plant.net.stats(SegmentId(i)).ok())
        .is_some_and(|st| st.items >= st.capacity);
    let mut moves: Vec<Move> = Vec::new();
    {
        let mut router = Route {
            seed,
            segs: &plant.segs,
            items: &plant.items,
            chutes: &plant.chutes,
            compartments: &plant.compartments,
            content,
            parts: &plant.parts,
            overload,
            missort_overload: s.missort_permille_overload,
            missort_base: s.missort_base_permille,
        };
        let _ = plant.net.step(&mut router, &mut moves);
    }
    for m in &moves {
        events_of_move(plant, m, seed, content, overload, out);
    }
    fill_units(plant, units_state, content, tick, out);
    cutoffs(plant, units_state, content, tick, out);
}

/// Events of one move between segments.
fn events_of_move(plant: &mut Plant, m: &Move, seed: u64, content: &ContentSet, overload: bool, out: &mut Out) {
    let parcel = ParcelId(m.item.0);
    let from = plant.segs[m.from.0 as usize].stage;
    let to = plant.segs[m.to.0 as usize].stage;
    let firm = plant.firm;
    let read_at = |plant: &Plant, seg: u32| {
        let part = plant.segs[seg as usize].part;
        let fail = plant
            .parts
            .get(&part)
            .and_then(|id| content.grid_parts.get(id))
            .zip(plant.items.get(&parcel))
            .map_or(0, |(gp, it)| fail_permille(gp, it.label_now()));
        reads(seed, parcel, part, fail)
    };
    match (from, to) {
        (Stage::Scanner, _) => {
            let read = read_at(plant, m.from.0);
            out.push((
                rule("sorting.scan"),
                Event::ParcelScanned { parcel, at: plant.place(m.from.0), carrier: firm, read },
            ));
        }
        (Stage::LetterSorter, _) => {
            let read = !matches!(to, Stage::LetterCheck | Stage::LetterReject);
            out.push((
                rule("sorting.scan"),
                Event::ParcelScanned { parcel, at: plant.place(m.from.0), carrier: firm, read },
            ));
        }
        _ => {}
    }
    if matches!(from, Stage::Check | Stage::LetterCheck)
        && let Some(it) = plant.items.get_mut(&parcel)
    {
        it.relabelled = true;
    }
    let (list, n) = match to {
        Stage::Chute(n) => (&plant.chutes, n),
        Stage::Compartment(n) => (&plant.compartments, n),
        _ => return,
    };
    let Some(target) = list[usize::from(n) - 1].target else { return };
    let Some(item) = plant.items.get(&parcel) else { return };
    let right = chute_for(list, item.target) == Some(usize::from(n) - 1);
    let at = plant.place(m.to.0);
    if right {
        out.push((rule("sorting.chute"), Event::ParcelSorted { parcel, at, carrier: firm, target }));
    } else {
        let why = if overload { "sorting.diverter_overload" } else { "sorting.missort_base" };
        out.push((rule(why), Event::ParcelMissorted { parcel, at, carrier: firm, target }));
    }
}

/// Take shipments, put loose ones on the belt, empty containers.
fn feed(plant: &mut Plant, units_state: &mut units::UnitsState, content: &ContentSet, _tick: Tick, out: &mut Out) {
    let site = plant.site;
    // gates: finish, dock, empty containers, put on the belt
    for gi in 0..plant.gates.len() {
        {
            let g = &mut plant.gates[gi];
            if g.vehicle.is_some() && g.queue.is_empty() && g.units.is_empty() {
                g.vehicle = None;
            }
        }
        if plant.gates[gi].vehicle.is_none()
            && let Some(w) = plant.yard.pop_front()
        {
            let part = plant.gates[gi].part;
            plant.gates[gi].vehicle = Some(w.vehicle);
            for p in w.loose {
                if plant.items.get(&p).is_some_and(|it| it.letter) {
                    plant.letters.push_back(p);
                } else {
                    plant.gates[gi].queue.push_back(p);
                }
            }
            for u in w.units {
                if let Some(unit) = units_state.units.get_mut(&u) {
                    unit.state = UnitStatus::Closed;
                    unit.at = Place::Part { site, part, offset_dm: 0 };
                    unit.site = site;
                }
                out.push((
                    rule("sorting.unload"),
                    Event::UnitUnloaded { unit: u, at: Dock::Site(site), from: Conveyance::Vehicle(w.vehicle) },
                ));
                plant.gates[gi].units.push_back(u);
            }
        }
        loop {
            let g = &mut plant.gates[gi];
            while let Some(&p) = g.queue.front() {
                if plant.net.offer(SegmentId(g.seg), ItemId(p.0)).is_err() {
                    break;
                }
                g.queue.pop_front();
            }
            if !g.queue.is_empty() {
                break;
            }
            let Some(u) = g.units.pop_front() else { break };
            open_unit(plant, units_state, u, Some(gi), content);
        }
    }
    // letter line
    if let Some(seg) = plant.seg_of(Stage::LetterLine) {
        loop {
            while let Some(&p) = plant.letters.front() {
                if plant.net.offer(SegmentId(seg), ItemId(p.0)).is_err() {
                    break;
                }
                plant.letters.pop_front();
            }
            if !plant.letters.is_empty() {
                break;
            }
            let Some(c) = plant.crates.pop_front() else { break };
            open_unit(plant, units_state, c, None, content);
        }
    }
    if plant.replan {
        plant.replan = false;
        refeed(plant, Stage::Hold, &[Stage::Sorter]);
        refeed(plant, Stage::LetterHold, &[Stage::LetterCheck, Stage::LetterSorter]);
    }
}

/// Shipments waiting for a chute look again after a change of the plan.
fn refeed(plant: &mut Plant, hold: Stage, into: &[Stage]) {
    let Some(h) = plant.seg_of(hold) else { return };
    let Some(to) = into.iter().find_map(|s| plant.seg_of(*s)) else { return };
    let mut taken = Vec::new();
    let _ = plant.net.take(SegmentId(h), usize::MAX, &mut taken);
    let list = if hold == Stage::Hold { &plant.chutes } else { &plant.compartments };
    for it in taken {
        let target = plant.items.get(&ParcelId(it.0)).map(|i| i.target);
        let has = target.is_some_and(|t| chute_for(list, t).is_some());
        if !(has && plant.net.offer(SegmentId(to), it).is_ok()) {
            let _ = plant.net.offer(SegmentId(h), it);
        }
    }
}

/// Empty a container at the gate (`gate`) or the letter line: shipments
/// to the belt or the letter line, letter crates to the letter line.
fn open_unit(plant: &mut Plant, units_state: &mut units::UnitsState, u: UnitId, gate: Option<usize>, _content: &ContentSet) {
    let site = plant.site;
    let Some(unit) = units_state.units.get_mut(&u) else { return };
    let (parcels, inner) = unit.empty_out();
    unit.at = Place::Store(site);
    unit.site = site;
    for p in parcels {
        let letter = plant.items.get(&p).is_some_and(|it| it.letter);
        match (letter, gate) {
            (false, Some(gi)) => plant.gates[gi].queue.push_back(p),
            _ => plant.letters.push_back(p),
        }
    }
    for c in inner {
        if let Some(cu) = units_state.units.get_mut(&c) {
            cu.at = Place::Part { site, part: plant.gates.get(gate.unwrap_or(0)).map_or(PartNo(0), |g| g.part), offset_dm: 0 };
            cu.site = site;
        }
        plant.crates.push_back(c);
    }
}

/// Kind of container to put under a chute for `target`.
fn kind_for(target: ChuteTarget, letters: bool, units_state: &units::UnitsState, site: SiteId) -> Option<UnitId> {
    if letters {
        return units_state.empties_at(site, &UnitKindId(LETTER_CRATE.into())).next();
    }
    if matches!(target, ChuteTarget::Country(_))
        && let Some(c) = units_state.empties_at(site, &UnitKindId(CONTAINER.into())).next()
    {
        return Some(c);
    }
    units_state.empties_at(site, &UnitKindId(ROLL_CAGE.into())).next()
}

/// Close a container with `cause`: a letter crate goes into the open roll
/// cage of its destination if there is room, everything else to the gate.
fn close_unit(plant: &mut Plant, units_state: &mut units::UnitsState, content: &ContentSet, id: UnitId, cause: Cause, out: &mut Out) {
    let site = plant.site;
    let gate = plant.gate_place();
    let Some(u) = units_state.units.get_mut(&id) else { return };
    u.state = UnitStatus::Closed;
    u.at = gate;
    let target = u.target.unwrap_or(ChuteTarget::Rest);
    let parcels = u.parcels.len() as u32;
    let kind = u.kind.clone();
    out.push((cause, Event::UnitClosed { unit: id, site, target, parcels }));
    if kind.as_str() == LETTER_CRATE
        && let Some(cage) = plant.chutes.iter().find(|c| c.target == Some(target)).and_then(|c| c.unit)
    {
        let cell = content.chain.units.sorting.cell_mm;
        let inner = units_state.units[&id].clone();
        let (Some(ck), Some(ik)) = (content.chain.units.get(&units_state.units[&cage].kind), content.chain.units.get(&inner.kind)) else {
            plant.staged.push(id);
            return;
        };
        if units_state.units.get_mut(&cage).is_some_and(|c| c.put_unit(ck, cell, &inner, ik).is_ok()) {
            if let Some(u) = units_state.units.get_mut(&id) {
                u.at = Place::Unit(cage);
            }
            return;
        }
    }
    plant.staged.push(id);
}

/// Move ripe shipments from chutes and compartments into their containers.
fn fill_units(plant: &mut Plant, units_state: &mut units::UnitsState, content: &ContentSet, _tick: Tick, out: &mut Out) {
    let data = &content.chain.units;
    let cell = data.sorting.cell_mm;
    let site = plant.site;
    for letters in [false, true] {
        let n = if letters { plant.compartments.len() } else { plant.chutes.len() };
        for i in 0..n {
            let stage = if letters { Stage::Compartment(i as u16 + 1) } else { Stage::Chute(i as u16 + 1) };
            let Some(seg) = plant.seg_of(stage) else { continue };
            loop {
                let Some(front) = plant.net.items_in(SegmentId(seg)).ok().and_then(|mut it| it.next()) else { break };
                let list = if letters { &plant.compartments } else { &plant.chutes };
                let Some(target) = list[i].target else { break };
                let uid = match list[i].unit {
                    Some(u) => u,
                    None => {
                        let Some(u) = kind_for(target, letters, units_state, site) else {
                            let kind = UnitKindId(if letters { LETTER_CRATE } else { ROLL_CAGE }.into());
                            units_state.note_stock(site, &kind, data.sorting.shortage_threshold);
                            break;
                        };
                        let place = plant.place(seg);
                        if let Some(unit) = units_state.units.get_mut(&u) {
                            unit.state = UnitStatus::Open;
                            unit.target = Some(target);
                            unit.at = place;
                        }
                        let list = if letters { &mut plant.compartments } else { &mut plant.chutes };
                        list[i].unit = Some(u);
                        u
                    }
                };
                let parcel = ParcelId(front.0);
                let Some(item) = plant.items.get(&parcel).copied() else { break };
                let piece = if item.letter { Piece::Letter { id: parcel } } else { Piece::Parcel { id: parcel, cells: item.cells } };
                let Some(kind) = data.get(&units_state.units[&uid].kind) else { break };
                match units_state.units[&uid].fits(kind, cell, piece) {
                    Ok(()) => {}
                    Err(PutError::Full) | Err(PutError::Shut) => {
                        let list = if letters { &mut plant.compartments } else { &mut plant.chutes };
                        list[i].unit = None;
                        close_unit(plant, units_state, content, uid, rule("sorting.unit_full"), out);
                        continue;
                    }
                    Err(PutError::NotAllowed) => break,
                }
                let mut got = Vec::new();
                if plant.net.take(SegmentId(seg), 1, &mut got).unwrap_or(0) == 0 {
                    break;
                }
                if let Some(u) = units_state.units.get_mut(&uid) {
                    let _ = u.put(kind, cell, piece);
                }
                plant.items.remove(&parcel);
            }
        }
    }
    for k in [ROLL_CAGE, LETTER_CRATE, CONTAINER] {
        units_state.note_stock(site, &UnitKindId(k.into()), data.sorting.shortage_threshold);
    }
}

/// Close everything for a destination whose cut-off has come.
fn cutoffs(plant: &mut Plant, units_state: &mut units::UnitsState, content: &ContentSet, tick: Tick, out: &mut Out) {
    let due: Vec<ChuteTarget> = plant.departures.iter().filter(|d| d.cutoff <= tick).map(|d| d.target).collect();
    if due.is_empty() {
        return;
    }
    plant.departures.retain(|d| d.cutoff > tick);
    for target in due {
        for letters in [true, false] {
            let n = if letters { plant.compartments.len() } else { plant.chutes.len() };
            for i in 0..n {
                let list = if letters { &mut plant.compartments } else { &mut plant.chutes };
                if list[i].target != Some(target) {
                    continue;
                }
                let Some(u) = list[i].unit else { continue };
                if units_state.units.get(&u).is_none_or(|x| x.is_empty()) {
                    continue;
                }
                list[i].unit = None;
                close_unit(plant, units_state, content, u, rule("sorting.cutoff"), out);
            }
        }
    }
}

/// Close at the cut-off: letter crates go to the gate as they are.
fn close_unit_no_content(plant: &mut Plant, units_state: &mut units::UnitsState, id: UnitId, cause: Cause, out: &mut Out) {
    let gate = plant.gate_place();
    let Some(u) = units_state.units.get_mut(&id) else { return };
    u.state = UnitStatus::Closed;
    u.at = gate;
    out.push((cause, Event::UnitClosed { unit: id, site: plant.site, target: u.target.unwrap_or(ChuteTarget::Rest), parcels: u.parcels.len() as u32 }));
    plant.staged.push(id);
}

// ----- interface for the other tracks -----

/// Give `site` its sorting plant (K when the site gets the role sorting).
pub fn install(g: &mut Game, site: SiteId, firm: FirmId, parts: &[PlantPart]) -> Result<(), PlantError> {
    let plant = Plant::build(site, firm, g.state.tick, parts, &g.content, g.rules.clock.seconds_per_tick)?;
    g.state.chain.sorting.plants.insert(site, plant);
    Ok(())
}

/// A vehicle reached `site` with loose shipments and containers (each
/// with the shipments inside, letter crates in roll cages included). It
/// docks at a free gate or waits in the yard.
pub fn arrive(g: &mut Game, site: SiteId, vehicle: VehicleId, loose: &[Incoming], units: &[(UnitId, Vec<Incoming>)]) -> bool {
    let Some(plant) = g.state.chain.sorting.plants.get_mut(&site) else { return false };
    let mut reg = |i: &Incoming| {
        plant.items.insert(
            i.parcel,
            Item { label: i.label, cells: i.cells, letter: i.letter, target: i.target, relabelled: false },
        );
    };
    loose.iter().for_each(&mut reg);
    units.iter().flat_map(|(_, v)| v.iter()).for_each(&mut reg);
    plant.yard.push_back(Waiting {
        vehicle,
        loose: loose.iter().map(|i| i.parcel).collect(),
        units: units.iter().map(|(u, _)| *u).collect(),
    });
    true
}

/// Next destinations of `site` from its routing table: the dispatcher
/// plans the chutes (G).
pub fn set_destinations(g: &mut Game, site: SiteId, targets: &[ChuteTarget]) {
    if let Some(p) = g.state.chain.sorting.plants.get_mut(&site) {
        p.set_destinations(targets);
    }
}

/// Next cut-offs of `site` (G).
pub fn set_departures(g: &mut Game, site: SiteId, departures: &[Departure]) {
    if let Some(p) = g.state.chain.sorting.plants.get_mut(&site) {
        p.departures = departures.to_vec();
    }
}

/// Staff present at part `no` of `site` (B).
pub fn set_staff(g: &mut Game, site: SiteId, no: PartNo, staff: u32) {
    if let Some(p) = g.state.chain.sorting.plants.get_mut(&site) {
        p.set_staff(no, staff);
    }
}

/// A vehicle at the gate takes the closed containers for `target`, lowest
/// id first, as long as `free_cells` last. Returns what it took; the rest
/// stays at the gate for the next departure.
pub fn load(g: &mut Game, site: SiteId, target: ChuteTarget, vehicle: VehicleId, free_cells: u32, cause: Cause, out: &mut Out) -> Vec<UnitId> {
    let content = g.content.clone();
    let cell = content.chain.units.sorting.cell_mm;
    let chain = &mut g.state.chain;
    let Some(plant) = chain.sorting.plants.get_mut(&site) else { return Vec::new() };
    let mut free = free_cells;
    let mut taken = Vec::new();
    plant.staged.sort();
    plant.staged.retain(|id| {
        let Some(u) = chain.units.units.get_mut(id) else { return false };
        if u.target != Some(target) {
            return true;
        }
        let need = content.chain.units.get(&u.kind).map_or(u32::MAX, |k| units::cells_outside(k, cell));
        if need > free {
            return true;
        }
        free -= need;
        u.state = UnitStatus::Loaded;
        u.at = Place::Vehicle(vehicle);
        taken.push(*id);
        out.push((cause.clone(), Event::UnitLoaded { unit: *id, at: Dock::Site(site), into: Conveyance::Vehicle(vehicle) }));
        false
    });
    taken
}

/// Figures of a site for `site.info` (B): shipments waiting on the plant
/// and the throughput of the chute sorter per hour.
pub fn figures(g: &Game, site: SiteId) -> Option<(u32, u32)> {
    let p = g.state.chain.sorting.plants.get(&site)?;
    let rate = p
        .segs
        .iter()
        .find(|s| s.stage == Stage::Sorter)
        .and_then(|s| p.parts.get(&s.part))
        .and_then(|id| g.content.grid_parts.get(id))
        .map_or(0, |gp| gp.throughput_per_hour);
    Some((p.backlog(), rate))
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track: the network keeps its items, and no
/// shipment is both on a plant and in a container.
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let units = &g.state.chain.units;
    for p in g.state.chain.sorting.plants.values() {
        if let Err(e) = p.net.check() {
            g.violation(out, "E-SIM-0160", "sorting.network_consistent", format!("plant of site {}: {e:?}", p.site.0));
        }
        for u in units.units.values() {
            for parcel in &u.parcels {
                if p.items.contains_key(parcel) {
                    g.violation(out, "E-SIM-0012", "parcel.one_place", format!("shipment {} is on the plant of site {} and in container {}", parcel.0, p.site.0, u.id.0));
                }
            }
        }
    }
}

/// `sortplan.set`: the player gives chutes their destinations. Chutes set
/// so stay when the dispatcher plans again. A changed chute closes its
/// container with the old destination (nothing mixes).
pub(crate) fn cmd_sortplan_set(g: &mut Game, cx: &mut Cx, site: SiteId, chutes: &[ChuteAssignment]) -> Result<(), Reject> {
    let chain = &mut g.state.chain;
    let Some(plant) = chain.sorting.plants.get_mut(&site) else {
        return Err(Reject::new(RejectCode::UnknownSite));
    };
    if plant.firm != cx.firm {
        return Err(Reject::new(RejectCode::NotOwner));
    }
    let n = plant.chutes.len();
    if chutes.iter().any(|a| a.chute.0 == 0 || usize::from(a.chute.0) > n) {
        return Err(Reject::new(RejectCode::SortplanSetUnknownChute));
    }
    for a in chutes {
        let i = usize::from(a.chute.0) - 1;
        if plant.chutes[i].target == Some(a.target) {
            plant.chutes[i].by_player = true;
            continue;
        }
        if let Some(u) = plant.chutes[i].unit.take() {
            let empty = chain.units.units.get(&u).is_none_or(Unit::is_empty);
            if empty {
                if let Some(x) = chain.units.units.get_mut(&u) {
                    x.state = UnitStatus::Empty;
                    x.target = None;
                    x.at = Place::Store(site);
                }
            } else {
                close_unit_no_content(plant, &mut chain.units, u, cx.cause.clone(), &mut cx.out);
            }
        }
        plant.chutes[i] = Chute { target: Some(a.target), by_player: true, unit: None };
    }
    plant.replan = true;
    cx.emit(Event::SortplanChanged { site, chutes: chutes.len() as u16 });
    Ok(())
}

/// `query.site.sortplan`.
pub(crate) fn query_site_sortplan(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let site = SiteId(crate::query::arg_u64(args, "site")? as u32);
    let Some(p) = g.state.chain.sorting.plants.get(&site) else {
        // a site without a sorting plant has an empty plan
        let view = SortplanView { implemented: true, site: Some(site), chutes: Vec::new(), compartments: Vec::new() };
        return Ok(serde_json::to_value(view).expect("views serialize"));
    };
    let view = SortplanView {
        implemented: true,
        site: Some(site),
        chutes: p
            .chutes
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                c.target.map(|target| ChuteRow {
                    chute: ChuteId(i as u16 + 1),
                    target,
                    set_by: if c.by_player { SetBy::Player } else { SetBy::Dispatcher },
                })
            })
            .collect(),
        compartments: p
            .compartments
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.target.map(|target| CompartmentRow { compartment: i as u16 + 1, target }))
            .collect(),
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

// Events of this track: `parcel.scanned`, `parcel.missorted`, `parcel.sorted`, `sortplan.changed`.

#[cfg(test)]
mod tests;
